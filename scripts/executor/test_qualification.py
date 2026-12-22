"""Offline Codex qualification. Requires the pinned SDK and release verifier."""

import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
AUTH = HERE.parent / "auth"
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import test_offline as client
from isolation import PROCESS_DENY, filter_calls


def no_network():
    # The verifier uses an anonymous socket pair for stdio. Neither process
    # may create or connect a network socket.
    filter_calls(PROCESS_DENY + " socket connect sendto sendmsg sendmmsg")


def expect(p, value):
    if not select.select([p.stdout], [], [], 600)[0] or p.stdout.readline(64) != value + "\n":
        raise RuntimeError("offline check failed")


def stage(root):
    for name in ("scripts/auth", "scripts/executor", "crates/atomos-provider/fixtures"):
        (root / name).mkdir(parents=True)
    auth = root / "scripts/auth"
    for source in AUTH.glob("*.mjs"):
        if not source.name.endswith(".test.mjs"):
            shutil.copyfile(source, auth / source.name)
    (auth / "node_modules").symlink_to((AUTH / "node_modules").resolve(strict=True))
    shutil.copy(os.environ["ATOMOS_QUALIFICATION_DECODER"], auth / "qualification-decode")
    fixture = Path("crates/atomos-provider/fixtures/qualification.sse")
    shutil.copyfile(ROOT / fixture, root / fixture)
    for name in ("qualification.mjs", "qualification.test.mjs", "qualification-auth.test.mjs"):
        shutil.copyfile(HERE / name, root / "scripts/executor" / name)
    return root / "scripts/executor/qualification.test.mjs"


def run(binary, root):
    script = stage(root)
    env = dict(PATH="/usr/bin:/bin", HOME=str(root), TMPDIR=str(root))
    with subprocess.Popen(["/usr/bin/node", script], cwd=root, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, preexec_fn=no_network) as broker:
        try:
            expect(broker, "ready")
            print("PASS simulated renewal, catalog, approval, fixed disclosure, quota, unknown usage and duplicate refusal", flush=True)
            client.DEADLINE = 120
            client.exercise(root, binary, broker, single=True)
            print("PASS one app-server turn, simulated Responses stream and independent verifier", flush=True)
            broker.stdin.close()
            expect(broker, "settled")
            if broker.wait(timeout=20):
                raise RuntimeError("broker failed")
            print("PASS shared usage, replay protection and independent browser serial", flush=True)
        finally:
            if broker.poll() is None:
                broker.kill()


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or os.getuid() == 0 or len(sys.argv) != 2:
        sys.exit("Run unprivileged with python3 -I -B test_qualification.py /path/to/codex")
    os.umask(0o077)
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
        run(Path(sys.argv[1]).resolve(strict=True), Path(tmp))
