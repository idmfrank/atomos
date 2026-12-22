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


def command(role, release, account=None):
    if role not in (*ROLES, "status") or (role == "status") != bool(account):
        raise ValueError("invalid role")
    props = [
        "Type=exec", "UMask=0077", "LimitCORE=0", "RuntimeMaxSec=180",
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
    if account:
        uid, vault, anchor = account
        if uid <= 0 or not re.fullmatch("[a-f0-9]{32}", anchor):
            raise ValueError("invalid account")
        props += ["User=" + str(uid), "BindReadOnlyPaths=" + str(vault) + ":/opt/account"]
        args.append(anchor)
    else:
        props.append("DynamicUser=yes")
    return ["/usr/bin/systemd-run", "--quiet", "--collect", "--wait", "--pipe",
            "--unit=atomos-" + role + "-" + secrets.token_hex(5),
            *("--property=" + p for p in props),
            "/usr/bin/python3", "-I", "-B", SCRIPT, role, *args]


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


def account_status(release, account):
    # Start only after the three synthetic processes have exited. The status
    # process has no transport and never shares pipes with the client.
    with ExitStack() as stack:
        child, _, _ = launch(stack, "status", release, account)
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
        result = json.loads(line(child))
        finish(child)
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


def run(release, account=None):
    def deadline(*_):
        raise TimeoutError
    if os.geteuid() != 0 or not __debug__ or not sys.flags.isolated:
        raise RuntimeError("isolated system launcher required")
    if not re.fullmatch(r"/run/atomos-[a-z0-9_-]+", str(release)):
        raise RuntimeError("unexpected staging location")
    for path in [release, *release.rglob("*")]:
        if (path.is_symlink() or path.stat().st_uid or path.stat().st_mode & 0o022
                or not (path.is_dir() or path.is_file())):
            raise RuntimeError("unsafe service release")
    signal.signal(signal.SIGALRM, deadline)
    signal.alarm(180)
    try:
        rehearsal(release)
        print("PASS separate service users, private networks, simulated Codex turns and restricted check.",
              flush=True)
        if account:
            signal.alarm(180)
            account_status(release, account)
    finally:
        signal.alarm(0)
