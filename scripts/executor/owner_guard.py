"""Confine the single account process before accepting its private pipe."""

import os
import socket
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from isolation import READ, PROCESS_DENY, filter_calls, restrict


def enter(folder, vault, anchor, mode):
    live = mode in ("review", "project")
    if not live and mode not in ("rehearse", "project-test"):
        raise ValueError
    auth = folder.parent / "auth"
    paths = [("/usr", READ), ("/usr/bin/node", 5), ("/lib64/ld-linux-x86-64.so.2", 5),
             (folder.parent, READ), (auth / "qualification-decode", 5),
             (vault, READ | 2 | 16 | 32 | 128 | 256 | 8192 | 16384), ("/dev/null", 6)]
    if live:
        paths += [("/etc/hosts", 4), ("/etc/nsswitch.conf", 4)]
    else:
        paths.append((folder.parents[1] / "crates/atomos-provider/fixtures/qualification.sse", 4))
    for path in ("/usr/lib/ssl/openssl.cnf", "/etc/ld.so.cache", "/etc/localtime", "/dev/urandom"):
        if Path(path).exists():
            paths.append((path, 4))
    restrict(paths, 443 if live else None)
    # The independent decoder uses socketpair for stdio.
    if live:
        filter_calls(PROCESS_DENY + " bind listen", tcp=True)
    else:
        filter_calls(PROCESS_DENY + " socket connect sendto sendmsg sendmmsg")
    print("confined", os.getuid(), flush=True)
    os.execve("/usr/bin/node", ["node", str(folder / "owner-pipe.mjs"), mode, str(vault), anchor],
              {"PATH": "/usr/bin:/bin", "HOME": "/tmp", "TMPDIR": "/tmp", "LANG": "C.UTF-8"})


def main(mode, anchor, port):
    os.umask(0o077)
    vault = Path("/opt/account")
    if os.getuid() == 0 or not __debug__ or not sys.flags.isolated or not (
            os.statvfs(HERE).f_flag & os.ST_RDONLY) or (mode != "canary" and vault.stat().st_uid != os.getuid()):
        raise RuntimeError
    if mode in ("rehearse", "project-test"):
        if {name for _, name in socket.if_nameindex()} != {"lo"} or port != "0":
            raise RuntimeError
    elif mode in ("review", "project", "canary"):
        # A listening local canary must time out under the unit's IP deny rule.
        # Refusal is inconclusive. Fail closed on a missing listener or filter.
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
            probe.settimeout(1)
            try:
                probe.connect(("127.0.0.1", int(port)))
            except TimeoutError:
                pass
            else:
                raise RuntimeError
        if mode == "canary":
            if vault.exists():
                raise RuntimeError
            print("blocked", flush=True)
            return
    enter(HERE, vault, anchor, mode)


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except BaseException:
        os._exit(1)
