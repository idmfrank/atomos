"""One owner-supervised qualification. No unattended entry point."""

import ipaddress
import json
import os
from pathlib import Path
import re
import signal
import socket
import struct
import subprocess as sp
import sys
import time
import warnings
from contextlib import ExitStack
from getpass import GetPassWarning, getpass

sys.path.insert(0, str(Path(__file__).resolve().parent))
import services as svc
import project_task


def policy(release, live):
    records = []
    for name in ("auth.openai.com", "api.openai.com"):
        if live:
            answers = socket.getaddrinfo(name, 443, socket.AF_INET, socket.SOCK_STREAM)
            addresses = sorted({ipaddress.IPv4Address(a[4][0]) for a in answers})
            if not addresses or any(not a.is_global or a.is_multicast for a in addresses):
                raise RuntimeError("unexpected resolution")
        else:
            addresses = ["127.0.0.2"]
        records.extend((str(a), name) for a in addresses)
    for name, content in [("hosts", "".join(a + " " + n + "\n" for a, n in records)),
                          ("nsswitch.conf", "hosts: files\npasswd: files\ngroup: files\n")]:
        with (release / name).open("x") as output:
            output.write(content)
        (release / name).chmod(0o444)
    return sorted({a + "/32" for a, _ in records})


def launch(stack, release, role, account, addresses, port):
    args = svc.command(role, release, account, addresses=addresses, port=port)
    unit = next(a.split("=", 1)[1] for a in args if a.startswith("--unit="))
    child = sp.Popen(args, stdin=sp.PIPE, stdout=sp.PIPE, close_fds=True,
                     env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})

    def close():
        # Killing the systemd-run client alone would leave its service alive.
        if child.poll() is None:
            sp.run(["/usr/bin/systemctl", "stop", unit], capture_output=True, timeout=15)
        svc.stop(child)

    stack.callback(close)
    return child


def decision(review):
    svc.validate_terms(review)
    if (not re.fullmatch("[0-9a-f]{64}", review["decision"])
            or not time.time() < review["expires"] <= time.time() + 121
            or review["route"] != "chatgpt_plan" or review["expected_text"] != "5"
            or review["deadline_ms"] != 30000 or review["response_byte_limit"] != 262144):
        raise RuntimeError("unexpected review")
    svc.show_terms(review)
    print("Prior calls", review["prior_calls"], "retained units", review["prior_retained_units"],
          "including unresolved usage. Maximum calls", review["aggregate_calls"])
    print("Deadline 30 seconds. Response limit 262144 bytes. This can exhaust included usage.")
    print("Confirm all account checks still hold and accept the prior holds and displayed limits.")
    phrase = "CODEX " + review["decision"][:16]
    return input("Within two minutes type " + phrase + " to send once. Enter declines. ") == phrase


def exchange(child, client, secret, idle, approve):
    try:
        frame = svc.line(client, 262144)
        if not 20 <= len(secret) <= 1024 or not idle():
            raise RuntimeError("owner unavailable")
        svc.write(child, struct.pack(">HI", len(secret), len(frame)))
        svc.write(child, secret)
        svc.write(child, frame)
    finally:
        secret[:] = bytes(len(secret))
    reviewed = False
    for _ in range(12):
        event = json.loads(svc.line(child, 4096))
        if event == {"idle": True} and idle():
            svc.write(child, b"\x01")
        elif list(event) == ["review"] and not reviewed:
            review = event["review"]
            svc.validate_terms(review)
            if not approve(review) or not idle():
                child.stdin.close()
                child.wait(timeout=15)
                print("Declined before reservation.")
                return
            reviewed = True
            svc.write(child, review["decision"].encode("ascii"))
        elif list(event) == ["receipt"] and reviewed:
            svc.finish(child)
            return deliver(event["receipt"], client)
        else:
            raise RuntimeError("unexpected owner event")
    raise RuntimeError("too many owner events")


def deliver(receipt, client):
    if (receipt["state"] != "closed" or receipt["authorized_requests"] != 0
            or receipt["outcome"] not in ("matched", "mismatch", "paused", "unknown")
            or type(receipt["retained_units"]) is not int):
        raise RuntimeError("invalid settlement")
    print("Saved outcome", receipt["outcome"], "retained units", receipt["retained_units"],
          "zero requests authorized. Do not repeat.", flush=True)
    if receipt["outcome"] != "matched":
        return
    usage = receipt["usage"]
    if set(usage) != {"input", "output", "cached", "reasoning"} or any(
            type(v) is not int or v < 0 for v in usage.values()):
        raise RuntimeError("invalid usage")
    svc.write(client, json.dumps(dict(state="ready", ledger="matched", text="5", usage=usage)).encode() + b"\n")
    svc.expect(client, b"matched\n")
    svc.finish(client)
    print("PASS Codex acknowledged the fixed answer after the saved usage check.", flush=True)
    return True


def implement(control, project, invoke, check):
    """One supervised conversation assignment. Never poll or retry an uncertain send."""
    if not re.fullmatch("[a-f0-9]{32}", project):
        raise ValueError("invalid project")
    scope = control(dict(kind="next", project=project))
    if scope is None:
        return "idle"
    if (project_task.preview(control, project, scope["task"]) != scope
            or not scope["prompt"].startswith("Build one small offline command-line application.")):
        raise RuntimeError("application selection changed")
    result = invoke(scope)
    if result != "checking":
        return result
    return check(dict(project=project, task=scope["task"]))


def design_once(release, account, *, catalog_binding, project, maintenance=None, fixture=False):
    """One queued design in this project. Do not touch the account when idle."""
    if not fixture and catalog_binding[-1] != account[2]:
        raise RuntimeError("design binding changed")
    control = project_task.catalog_channel(*catalog_binding)
    scope = control(dict(kind="next_design", project=project))
    if scope is None:
        return "idle"
    if (project_task.preview(control, project, scope["task"]) != scope
            or not scope["prompt"].startswith(("Design one offline records app.", "Write the requested documents."))):
        raise RuntimeError("design selection changed")
    return supervise(release, account, fixture=fixture, maintenance=maintenance,
                     selection=(control, project, scope["task"]))


def watch_planning(release, account, *, catalog_binding, project, maintenance=None, fixture=False):
    """Site launcher arms one project for up to 15 minutes. Never loop on a result."""
    if not fixture and catalog_binding[-1] != account[2]:
        raise RuntimeError("planner binding changed")
    control = project_task.catalog_channel(*catalog_binding, planning=True)

    def invoke(scope):
        return supervise(release, account, fixture=fixture, maintenance=maintenance,
                         selection=(control, project, scope["task"]))

    deadline = time.monotonic() + 900
    while time.monotonic() < deadline:
        result = project_task.dispatch_plan(control, project, invoke)
        if result != "idle":
            return result
        time.sleep(5)
    return "idle"


def supervise(release, account, *, fixture=False, maintenance=None, selection=None):
    """Site integration supplies a trusted maintenance context yielding an idle/reader check."""
    svc.check_release(release)
    uid, vault, anchor = account
    if not vault.is_absolute() or vault.resolve() != vault or vault.stat().st_uid != uid:
        raise RuntimeError("invalid binding")
    scope = None
    if selection is not None:
        control, project, task = selection
        scope = project_task.preview(control, project, task)
    if fixture:
        if vault.parent.parent != release.parent or vault.parent.stat().st_uid != 0 or vault.parent.stat().st_mode & 0o077 or anchor != "a" * 32 or maintenance is not None:
            raise RuntimeError("private disposable account required")
    else:
        if not maintenance or not all(s.isatty() for s in (sys.stdin, sys.stdout, sys.stderr)):
            raise RuntimeError("interactive owner required")
        print("Confirm the same personal account and included capacity for every plan window and app.")
        print("App cap below 100%, app credits off, only this installation sending. No paid fallback.")
        if input("Type AUTH for name resolution, renewal if needed and catalog only. Enter cancels. ") != "AUTH":
            return

    def deadline(*_):
        raise TimeoutError

    old = signal.signal(signal.SIGALRM, deadline)
    signal.alarm(310)
    try:
        with ExitStack() as stack:
            idle = (lambda: True) if fixture else stack.enter_context(maintenance())
            if not idle():
                raise RuntimeError("workspace unavailable")
            if scope and project_task.preview(control, project, task) != scope:
                raise RuntimeError("selection changed")
            addresses = policy(release, not fixture)
            listener = stack.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            port = listener.getsockname()[1]
            if fixture:
                probe = launch(stack, release, "canary", None, addresses, port)
                svc.expect(probe, b"blocked\n")
                svc.finish(probe)
                print("PASS local network denial check.", flush=True)
            role = ("rehearse" if fixture else "review") if not scope else ("project-test" if fixture else "project")
            child = launch(stack, release, role, account,
                           addresses, 0 if fixture else port)
            svc.expect(child, ("confined %d\n" % uid).encode())
            client, other, _ = svc.launch(stack, "project-client" if scope else "turn", release)
            if other == uid:
                raise RuntimeError("shared identity")
            if scope:
                if fixture:
                    secret = bytearray(b"disposable sdk policy passphrase")
                else:
                    with warnings.catch_warnings():
                        warnings.simplefilter("error", GetPassWarning)
                        secret = bytearray(getpass("AtomOS vault passphrase: "), "utf8")
                approve = (lambda t: t["prior_calls"] == 19) if fixture else project_task.decision
                return project_task.exchange(child, client, secret, idle, approve, control,
                                             scope, simulated=fixture)
            if fixture:
                return exchange(child, client, bytearray(b"disposable sdk policy passphrase"),
                                idle, lambda terms: terms["prior_calls"] == 18)
            with warnings.catch_warnings():
                warnings.simplefilter("error", GetPassWarning)
                secret = bytearray(getpass("AtomOS vault passphrase: "), "utf8")
            return exchange(child, client, secret, idle, decision)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, old)
