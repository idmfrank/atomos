#!/usr/bin/env python3
"""Equivalent fixture read: in-process SDK vs isolated executable round trip."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[1]
target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
binary = target / "release/atomos-tools"
reference = target / "release/examples/read_reference"
with tempfile.TemporaryDirectory(prefix="atomos-tools-bench-") as d:
    scope = Path(d) / "workspace"
    scope.mkdir(mode=0o700)
    args = [str(binary), "--workspace", str(scope), "--max-bytes", "1048576",
            "--max-entries", "256", "--reserve-bytes", "65536"]
    def invoke(request):
        p = subprocess.run(args, input=json.dumps(request), text=True, capture_output=True, timeout=8)
        assert p.returncode == 0 and p.stderr == ""
        result = json.loads(p.stdout)
        assert result["ok"]
        return result["output"]
    invoke({"op": "initialize"})
    invoke({"op": "create", "path": "fixture.txt", "text": "x" * 8192})
    original = (scope / "fixture.txt").read_bytes()
    expected = hashlib.sha256(original).hexdigest()
    direct = subprocess.run([str(reference), str(scope)], capture_output=True, text=True, timeout=8, check=True)
    reference_result = json.loads(direct.stdout)
    assert reference_result["bytes"] == 8192 and reference_result["sha256"] == expected
    measured = []
    for _ in range(30):
        start = time.monotonic_ns()
        result = invoke({"op": "read", "path": "fixture.txt"})
        measured.append(time.monotonic_ns() - start)
        assert result["text"] == "x" * 8192 and result["sha256"] == expected
    assert (scope / "fixture.txt").read_bytes() == original
    for mode, values in [("in_process", reference_result["samples_ns"]), ("isolated_round_trip", measured)]:
        values = sorted(values)
        assert len(values) == 30
        print(f"tool_read mode={mode} samples=30 bytes=8192 errors=0 p50_ms={values[15]/1e6:.6f} p95_ms={values[28]/1e6:.6f} p99_ms={values[29]/1e6:.6f}")
    print("PASS: identical fixture contents, hash and final state; no mutation or inference during read comparison")
