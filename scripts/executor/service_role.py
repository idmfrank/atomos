"""Fixed roles for the offline system-service rehearsal."""

import os
import json
import hashlib
import socket
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from isolation import READ, offline_account, restrict


def check_service(role, vault):
    # Check effects inside the unit before accepting any work or credentials.
    if os.getuid() == 0 or not __debug__ or not sys.flags.isolated:
        raise RuntimeError
    if {name for _, name in socket.if_nameindex()} != {"lo"}:
        raise RuntimeError
    if not os.statvfs(HERE).f_flag & os.ST_RDONLY:
        raise RuntimeError
    if role in ("status", "preview"):
        if not vault.is_dir() or not os.statvfs(vault).f_flag & os.ST_RDONLY:
            raise RuntimeError
    elif vault.exists():
        raise RuntimeError
    print("isolated", os.getuid(), os.stat("/proc/self/ns/net").st_ino, flush=True)


def node(entry, *args):
    os.execve("/usr/bin/node", ["node", "--no-warnings", str(HERE / entry), *args],
              {"PATH": "/usr/bin:/bin", "HOME": "/tmp", "TMPDIR": "/tmp", "LANG": "C.UTF-8"})


def dispatch(role, binary, vault, anchor=None):
    if role in ("status", "preview"):
        paths = [("/usr", READ), ("/usr/bin/node", 5), ("/lib64/ld-linux-x86-64.so.2", 5),
                 (HERE.parent, READ),
                 (vault, READ), ("/dev/null", 6)]
        for path in ("/usr/lib/ssl/openssl.cnf", "/etc/ld.so.cache", "/etc/localtime", "/dev/urandom"):
            if Path(path).exists():
                paths.append((path, 4))
        restrict(paths)
        offline_account()
        node("account-status.mjs", str(vault), anchor, *(["--codex-preview"] if role == "preview" else []))
    if role == "broker":
        offline_account()
        node("fixture.mjs", "stdio")
    from test_offline import SNAPSHOT, exercise, run_check
    if role == "check":
        if sys.stdin.readline(16) != "check\n":
            raise RuntimeError
        print(run_check(SNAPSHOT), flush=True)
    elif role == "project-client":
        import test_offline
        test_offline.DEADLINE = 300
        prompt = json.loads(sys.stdin.readline(8192))
        peer = SimpleNamespace(stdin=sys.stdout, stdout=sys.stdin)
        with tempfile.TemporaryDirectory(dir="/tmp") as temp:
            answer = exercise(Path(temp), binary, peer, single=True, project_prompt=prompt)
        print(hashlib.sha256(answer.encode()).hexdigest(), flush=True)
    elif role == "turn":
        import test_offline
        test_offline.DEADLINE = 300
        peer = SimpleNamespace(stdin=sys.stdout, stdout=sys.stdin)
        with tempfile.TemporaryDirectory(dir="/tmp") as temp:
            exercise(Path(temp), binary, peer, single=True)
        print("matched", flush=True)
    elif role == "client":
        def remote_check(snapshot):
            if snapshot is not SNAPSHOT:
                raise RuntimeError
            print("check", flush=True)
            return sys.stdin.readline(32).strip()

        peer = SimpleNamespace(stdin=sys.stdout, stdout=sys.stdin)
        with tempfile.TemporaryDirectory(dir="/tmp") as temp:
            exercise(Path(temp), binary, peer, remote_check)
    else:
        raise RuntimeError


if __name__ == "__main__":
    os.umask(0o077)
    try:
        role = sys.argv[1]
        store = Path("/opt/account")
        check_service(role, store)
        dispatch(role, Path("/opt/release/codex"), store, *sys.argv[2:])
    except BaseException:
        os._exit(1)
