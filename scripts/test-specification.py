"""Offline development compatibility check. Requires the pinned project CLI."""
import json
import os
from pathlib import Path
import subprocess
import sys
from contextlib import ExitStack
import unittest


sys.path.insert(0, str(Path(__file__).resolve().parent))
from managed_scratch import scratch

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "tools/openspec/bin/openspec"
FIXTURES = ROOT / "crates/atomos-spec/fixtures"
TARGET = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
PREVIEW = TARGET / "release/examples/preview"


class Interop(unittest.TestCase):
    def setUp(self):
        contexts = ExitStack()
        self.addCleanup(contexts.close)
        self.root = contexts.enter_context(scratch())
        self.project = self.root / "project"
        self.project.mkdir()
        self.env = dict(HOME=str(self.root), TMPDIR=str(self.root), PATH=os.environ["PATH"], CI="1",
                        XDG_CONFIG_HOME=str(self.root / "config"),
                        XDG_DATA_HOME=str(self.root / "data"),
                        XDG_CACHE_HOME=str(self.root / "cache"), LANG="C.UTF-8")
        (self.project / "openspec").mkdir()
        (self.project / "openspec/config.yaml").write_bytes(
            (ROOT / "openspec/config.yaml").read_bytes())

    def invoke(self, *args, data=b"", ok=True):
        result = subprocess.run(args, cwd=self.project, env=self.env, input=data,
                                capture_output=True, timeout=20)
        self.assertEqual(result.returncode == 0, ok, "unexpected command status")
        return result.stdout

    def test_snapshot_and_refusals(self):
        self.assertEqual(self.invoke(CLI, "--version").strip(), b"2.4.1")
        data = (FIXTURES / "draft.json").read_bytes()
        expected = (FIXTURES / "expected.md").read_bytes()
        preview = self.invoke(PREVIEW, data=data)
        self.assertEqual(preview, expected)
        self.assertEqual(self.invoke(PREVIEW, data=data), expected)
        self.assertEqual(self.invoke(PREVIEW, data=b"x" * 4097, ok=False), b"")
        untrusted = dict(json.loads(data), approved=True)
        self.assertEqual(self.invoke(PREVIEW, data=json.dumps(untrusted).encode(),
                                     ok=False), b"")

        spec = self.project / "openspec/specs/reading-group/spec.md"
        spec.parent.mkdir(parents=True)
        spec.write_bytes(preview)
        validate = (CLI, "validate", "--specs", "--strict", "--no-interactive", "--json")
        report = json.loads(self.invoke(*validate))
        self.assertEqual([(i["id"], i["valid"]) for i in report["items"]],
                         [("reading-group", True)])
        obj = json.loads(self.invoke(CLI, "show", "reading-group", "--type", "spec", "--json"))
        self.assertEqual(obj["overview"], "Make the next meeting accessible.\n\n"
                         "Constraint: Keep all contact details private.")
        requirement, = obj["requirements"]
        self.assertEqual(requirement["name"], "reading-group")
        self.assertEqual(requirement["text"], "The plan SHALL offer a remote reading option.")
        scenario, = requirement["scenarios"]
        self.assertEqual(scenario["name"], "Check reading-group")
        self.assertEqual(scenario["rawText"].strip(),
                         "- **WHEN** a member cannot attend in person\n"
                         "- **THEN** the agenda lists a remote option.")
        self.assertEqual(spec.read_bytes(), expected)
        # Structure alone cannot detect a change in intent.
        altered = preview.replace(b"offer a remote", b"prohibit a remote")
        spec.write_bytes(altered)
        self.assertTrue(json.loads(self.invoke(*validate))["items"][0]["valid"])
        self.assertNotEqual(spec.read_bytes(), expected)
        spec.write_bytes(preview.split(b"#### Scenario:")[0])
        failed = json.loads(self.invoke(*validate, ok=False))
        self.assertFalse(failed["items"][0]["valid"])

    def test_development_guidance(self):
        self.invoke(CLI, "new", "change", "review-agenda")
        data = json.loads(self.invoke(CLI, "instructions", "specs", "--change",
                                      "review-agenda", "--json"))
        self.assertEqual(data["schemaName"], "spec-driven")
        self.assertIn("No inferred execution grants", data["context"])
        self.assertTrue(any("WHEN and THEN" in rule for rule in data["rules"]))


if __name__ == "__main__":
    unittest.main()
