"""Run one synthetic Python check on a bounded snapshot, never in a checkout."""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def run_check(snapshot):
    # Materialize bytes, never caller-owned paths, links, dotfiles or Git config.
    if not 1 <= len(snapshot) <= 32 or "check.py" not in snapshot:
        raise ValueError("incomplete snapshot")
    if any(not re.fullmatch(r"[a-z][a-z0-9_]{0,48}\.py", name) or type(data) is not bytes
           for name, data in snapshot.items()) or sum(map(len, snapshot.values())) > 262144:
        raise ValueError("invalid snapshot")
    with tempfile.TemporaryDirectory(prefix="check-", dir="/tmp") as tmp:
        for name, data in snapshot.items():
            with (Path(tmp) / name).open("xb") as output:
                output.write(data)
        try:
            result = subprocess.run(
                ["/usr/bin/python3", "-I", "-B", "-S", str(Path(__file__).resolve()), "--child"],
                cwd=tmp, env={"LANG": "C.UTF-8"}, close_fds=True, timeout=4,
                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
        except subprocess.TimeoutExpired:
            return "timeout"
        return {0: "exited_zero", 125: "unavailable"}.get(result.returncode, "failed")


if __name__ == "__main__":
    if sys.argv[1:] != ["--child"] or not sys.flags.isolated or not sys.flags.no_site:
        sys.exit(125)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    try:
        from isolation import lock_test
        root = Path.cwd()
        os.closerange(3, 1 << 20)
        lock_test(root)
    except BaseException:
        os._exit(125)
    # No project import or compilation before both kernel restrictions apply.
    sys.path[0] = str(root)
    exec(compile(Path("check.py").read_bytes(), "check.py", "exec"),
         {"__name__": "__main__", "__file__": "check.py"})
