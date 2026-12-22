"""Transient system services. This module neither installs nor enables a unit."""

import getpass
import json
import os
import re
import secrets
import signal
import subprocess as sp
import sys
import warnings
from contextlib import ExitStack

ROLES = ("broker", "check", "client")
PREFIX = "/opt/release"
SCRIPT = PREFIX + "/scripts/executor/service_role.py"


def command(role, release, account=None, *, addresses=(), port=0):
    entry = role
    role = {"project": "review", "project-test": "rehearse", "project-client": "turn"}.get(role, role)
    if role not in (*ROLES, "turn", "status", "preview", "review", "rehearse", "canary") or (
            role in ("status", "preview", "review", "rehearse")) != bool(account):
        raise ValueError("invalid role")
    props = [
        "Type=exec", "UMask=0077", "LimitCORE=0", "RuntimeMaxSec=330" if role in ("turn", "review", "rehearse") else "RuntimeMaxSec=180",
        "MemoryMax=768M", "TasksMax=96", "NoNewPrivileges=yes",
        "ProtectSystem=strict", "ProtectHome=tmpfs", "PrivateDevices=yes",
        "PrivateNetwork=yes", "ProtectProc=invisible", "ProtectKernelTunables=yes",
        "ProtectControlGroups=yes", "ProtectKernelModules=yes", "RestrictSUIDSGID=yes",
        "RestrictNamespaces=yes", "LockPersonality=yes", "CapabilityBoundingSet=",
        "TemporaryFileSystem=/opt:ro /run:ro /var:ro /tmp:mode=1777,size=128M",
        "BindReadOnlyPaths=" + str(release) + ":" + PREFIX,
        "RestrictAddressFamilies=AF_UNIX AF_INET AF_NETLINK",
        "SystemCallArchitectures=native", "KillMode=control-group",
    ]
    args = []
    script = SCRIPT
    if account:
        uid, vault, anchor = account
        if uid <= 0 or not re.fullmatch("[a-f0-9]{32}", anchor):
            raise ValueError("invalid account")
        binding = "BindPaths=" if role in ("review", "rehearse") else "BindReadOnlyPaths="
        props += ["User=" + str(uid), binding + str(vault) + ":/opt/account"]
        args.append(anchor)
    else:
        props.append("DynamicUser=yes")
    if role in ("review", "rehearse", "canary"):
        script = PREFIX + "/scripts/executor/owner_guard.py"
        if role == "canary":
            args.append("-")
        args.append(str(port))
        props.append("StandardError=null")
        if role != "rehearse":
            if not port or not addresses:
                raise ValueError("missing network policy")
            props.remove("PrivateNetwork=yes")
            props += ["IPAddressDeny=any", "IPAddressAllow=" + " ".join(addresses)]
            for name in ("hosts", "nsswitch.conf"):
                props.append("BindReadOnlyPaths=" + str(release / name) + ":/etc/" + name)
    return ["/usr/bin/systemd-run", "--quiet", "--collect", "--wait", "--pipe",
            "--unit=atomos-" + role + "-" + secrets.token_hex(5),
            *("--property=" + p for p in props),
            "/usr/bin/python3", "-I", "-B", script, entry, *args]


def line(child, maximum=512):
    data = child.stdout.readline(maximum + 1)
    if not data.endswith(b"\n") or len(data) > maximum:
        raise RuntimeError("missing or oversized response")
    return data


def expect(child, value):
    if line(child) != value:
        raise RuntimeError("unexpected response")


def write(child, data):
    child.stdin.write(data)
    child.stdin.flush()


def stop(child):
    child.stdin.close()
    try:
        child.wait(timeout=6)
    except sp.TimeoutExpired:
        child.kill()
        child.wait()
    child.stdout.close()


def launch(stack, role, release, account=None):
    child = sp.Popen(command(role, release, account), stdin=sp.PIPE, stdout=sp.PIPE,
                     env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"}, close_fds=True)
    stack.callback(stop, child)
    match = re.fullmatch(rb"isolated ([0-9]+) ([0-9]+)\n", line(child))
    if not match:
        raise RuntimeError("missing isolation evidence")
    uid, network = map(int, match.groups())
    if not uid or network == os.stat("/proc/self/ns/net").st_ino:
        raise RuntimeError("service did not isolate")
    if account and uid != account[0]:
        raise RuntimeError("wrong account identity")
    return child, uid, network


def finish(child):
    child.stdin.close()
    if child.wait(timeout=15) or child.stdout.read(1):
        raise RuntimeError("service failed")


def relay(broker, check, client):
    # Forward two bounded frames only. No parser, shell or file operation
    # selected by a client. The only additional operation is the fixed check.
    expect(broker, b"ready\n")
    for turn in range(2):
        if turn:
            expect(client, b"check\n")
            write(check, b"check\n")
            expect(check, b"exited_zero\n")
            finish(check)
            write(client, b"exited_zero\n")
        write(broker, line(client, 262144))
        write(client, line(broker, 8192))
    expect(client, b"PASS two Codex turns, host-selected check and separate broker accounting\n")
    finish(client)
    finish(broker)


def rehearsal(release):
    with ExitStack() as stack:
        services = [launch(stack, role, release) for role in ROLES]
        if any(len({s[i] for s in services}) != len(ROLES) for i in (1, 2)):
            raise RuntimeError("service isolation shared")
        relay(*(s[0] for s in services))


def check_turn(client):
    # Synthetic service wiring only. The SDK and shared ledger are exercised
    # separately by test_qualification.py under an outbound socket denial.
    request = json.loads(line(client, 262144))
    body = request["body"]
    last = body["input"][-1]
    if (request["id"] != "request_0" or body["model"] != "gpt-6.3-astra"
            or body["store"] is not False or body["stream"] is not True
            or last["role"] != "user" or last["type"] != "message"
            or len(last["content"]) != 1 or last["content"][0]["type"] != "input_text"
            or last["content"][0]["text"] != "Reply with only the digit for 8 minus 3."):
        raise RuntimeError("unexpected synthetic turn")
    result = dict(state="ready", ledger="matched", text="5", usage=dict(input=20, output=4))
    write(client, json.dumps(result).encode() + b"\n")
    expect(client, b"matched\n")
    finish(client)


def show_preview(result):
    if result.get("authorized_requests") != 0:
        raise RuntimeError("invalid authority")
    if result.get("state") == "closed":
        if result.get("outcome") not in ("matched", "mismatch", "paused", "unknown"):
            raise RuntimeError("invalid outcome")
        print("Qualification already closed.", result["outcome"], "Do not repeat.")
        return
    terms = result["terms"]
    if (result.get("state") != "unused" or result.get("capacity") != "unchecked"
            or result.get("access") not in ("current", "renewal_required", "signed_out")
            or result.get("last_session") not in ("answered", "unused", "paused", "unknown")):
        raise RuntimeError("unexpected status")
    validate_terms(terms)
    print("PASS unused qualification. Access", result["access"], "last session", result["last_session"])
    print("Previous calls", terms["prior_calls"], "retained units", terms["prior_retained_units"])
    show_terms(terms)
    print("Capacity unchecked. Zero requests authorized. No renewal or inference.")


def validate_terms(terms, *, prompt="Reply with only the digit for 8 minus 3."):
    expected = {"model": "gpt-6.3-astra", "stream": True, "store": False,
                "reasoning": {"effort": "low"},
                "input": [{"role": "user", "content": prompt}]}
    if (terms["body"] != expected
            or terms["method"] != "POST" or terms["destination"] != "https://api.openai.com/v1/responses"
            or terms["max_requests"] != 1 or terms["provider_output_token_cap"] is not None
            or terms["app_credits"] is not False or terms["app_limit_below_100_percent"] is not True
            or any(terms[k] != 0 for k in ("tools", "redirects", "retries", "incremental_spend"))
            or any(type(terms[k]) is not int or terms[k] < 0 for k in ("prior_calls", "prior_retained_units"))
            or terms["aggregate_calls"] != terms["prior_calls"] + 1
            or terms["reserved_units"] != 1050000
            or terms["aggregate_planning_units"] != terms["prior_retained_units"] + 1050000):
        raise RuntimeError("unexpected qualification")


def show_terms(terms):
    print("One POST to", terms["destination"], json.dumps(terms["body"]))
    print("Projected units", terms["aggregate_planning_units"], "including one reservation of 1050000.")
    print("No output cap, history, tools, retries, redirects or paid fallback.")


def account_status(release, account, *, preview=False):
    # Start only after the three synthetic processes have exited. The status
    # process has no transport and never shares pipes with the client.
    with ExitStack() as stack:
        child, _, _ = launch(stack, "preview" if preview else "status", release, account)
        if not sys.stdin.isatty() or not sys.stderr.isatty():
            raise RuntimeError("interactive terminal required")
        with warnings.catch_warnings():
            warnings.simplefilter("error", getpass.GetPassWarning)
            secret = bytearray(getpass.getpass("AtomOS vault passphrase (local status only): "), "utf8")
        try:
            if not 20 <= len(secret) <= 1024:
                raise RuntimeError("invalid input")
            write(child, secret)
            child.stdin.close()
        finally:
            secret[:] = bytes(len(secret))
        result = json.loads(line(child, 4096 if preview else 512))
        finish(child)
        if preview:
            return show_preview(result)
        if (result.get("model") != "gpt-6.3-astra" or result.get("reserved_per_request") != 1050000
                or result.get("access") not in ("current", "renewal_required", "signed_out")
                or result.get("last_session") not in ("unused", "answered", "paused", "unknown")
                or result.get("authorized_requests") != 0 or result.get("live_inference_enabled") is not False
                or result.get("capacity") != "unchecked" or result.get("prior_provider_usage") != "unknown"
                or any(type(result.get(key)) is not int or result[key] < 0
                       for key in ("prior_calls", "prior_retained_units"))
                or result.get("projected_units_for_one") != result["prior_retained_units"] + 1050000):
            raise RuntimeError("invalid status")
        print("PASS local account and encrypted usage history. Access", result["access"])
        print("Previous calls", result["prior_calls"], "retained units", result["prior_retained_units"],
              "last session", result["last_session"])
        print("Preview only", result["model"], "projected units for one request", result["projected_units_for_one"])
        print("Included capacity unchecked. Zero requests authorized. Inference disabled.")


def check_release(release):
    if os.geteuid() != 0 or not __debug__ or not sys.flags.isolated:
        raise RuntimeError("isolated system launcher required")
    if not re.fullmatch(r"/run/atomos-[a-z0-9_-]+", str(release)):
        raise RuntimeError("unexpected staging location")
    for path in [release, *release.rglob("*")]:
        if (path.is_symlink() or path.stat().st_uid or path.stat().st_mode & 0o022
                or not (path.is_dir() or path.is_file())):
            raise RuntimeError("unsafe service release")


def run(release, account=None, *, preview=False):
    def deadline(*_):
        raise TimeoutError
    check_release(release)
    signal.signal(signal.SIGALRM, deadline)
    signal.alarm(180)
    try:
        rehearsal(release)
        print("PASS separate service users, private networks, simulated Codex turns and restricted check.",
              flush=True)
        if preview:
            with ExitStack() as stack:
                client, _, _ = launch(stack, "turn", release)
                check_turn(client)
            print("PASS single simulated Codex turn. No owner information used.", flush=True)
        if account:
            signal.alarm(180)
            account_status(release, account, preview=preview)
    finally:
        signal.alarm(0)
