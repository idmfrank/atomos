#!/usr/bin/env python3
"""Hosted-only private mount namespace and capability-admission proofs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "debug/atomos-tools"

def args(binary, workspace):
    return [str(binary), "--workspace", str(workspace), "--max-bytes", "1048576",
            "--max-entries", "256", "--reserve-bytes", "65536"]


def isolated_child():
    if os.getuid() != 0 or os.environ.get("GITHUB_ACTIONS") != "true":
        raise SystemExit("Disposable hosted namespace only")
    base, uid, gid, binary = Path(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), Path(sys.argv[5])
    if base.resolve() != base or not base.name.startswith("atomos-tools-mount-") or uid == 0 or base.stat().st_uid != uid:
        raise SystemExit("Unexpected fixture scope")
    workspace, outside = base / "workspace", base / "outside"
    command = args(binary, workspace)
    if sys.argv[6] == "mount":
        bridge = workspace / "bridge"
        bridge.mkdir(mode=0o700)
        os.chown(bridge, uid, gid)
        subprocess.run(["mount", "--bind", str(outside), str(bridge)], check=True,
                       capture_output=True, text=True)
        try:
            result = subprocess.run(command, input='{"op":"read","path":"bridge/sentinel"}',
                                    user=uid, group=gid, extra_groups=[], text=True, capture_output=True, timeout=8)
            assert result.returncode == 1 and json.loads(result.stdout)["error"] == "denied", "Mounted path was not denied"
            assert (outside / "sentinel").read_text() == "outside synthetic fixture"
        finally:
            subprocess.run(["umount", str(bridge)], check=True, capture_output=True)
    else:
        root = subprocess.run(command, input='{"op":"inspect"}', text=True, capture_output=True, timeout=8)
        assert root.returncode == 1 and json.loads(root.stdout)["error"] == "denied"
        privileged = ["setpriv", "--reuid", str(uid), "--regid", str(gid), "--clear-groups",
                      "--inh-caps", "+net_bind_service", "--ambient-caps", "+net_bind_service", *command]
        result = subprocess.run(privileged, input='{"op":"inspect"}', text=True, capture_output=True, timeout=8)
        assert result.returncode == 1 and json.loads(result.stdout)["error"] == "denied", "Inherited capabilities were not denied"
        child_entry = [*privileged[:-len(command)], str(binary), "--child-of", str(os.getpid()), *command[1:]]
        dropped = subprocess.run(child_entry, input='{"op":"inspect"}', text=True, capture_output=True, timeout=8)
        assert dropped.returncode == 0 and json.loads(dropped.stdout)["ok"], "Explicit child entry did not drop inherited capabilities"
    print("PASS")


class HostedMountTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="atomos-tools-mount-")
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.base.chmod(0o700)
        self.workspace, self.outside = self.base / "workspace", self.base / "outside"
        self.workspace.mkdir(mode=0o700)
        self.outside.mkdir(mode=0o700)
        sentinel = self.outside / "sentinel"
        sentinel.write_text("outside synthetic fixture")
        sentinel.chmod(0o600)
        p = subprocess.run(args(BIN, self.workspace), input='{"op":"initialize"}', text=True, capture_output=True, timeout=8)
        self.assertEqual(p.returncode, 0)
        self.assertTrue(json.loads(p.stdout)["ok"])

    def check(self, mode):
        p = subprocess.run(["sudo", "-n", "env", "GITHUB_ACTIONS=true", "unshare", "--mount",
                            "--propagation", "private", sys.executable, str(Path(__file__).resolve()),
                            "--child", str(self.base), str(os.getuid()), str(os.getgid()), str(BIN), mode],
                           capture_output=True, text=True, timeout=20)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stdout.strip(), "PASS")
        self.assertEqual((self.outside / "sentinel").read_text(), "outside synthetic fixture")

    def test_same_filesystem_bind_mount_cannot_escape_registered_scope(self):
        self.check("mount")

    def test_root_and_inherited_capabilities_do_not_grant_tool_authority(self):
        self.check("capabilities")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--child":
        isolated_child()
    else:
        if os.environ.get("GITHUB_ACTIONS") != "true" or os.getuid() == 0:
            raise SystemExit("Hosted-only tests; never run against deployment data.")
        unittest.main(verbosity=2)
