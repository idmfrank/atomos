"""Run with Internet sockets denied, disposable storage and an external file size limit."""
import runpy
import subprocess
import unittest
from pathlib import Path

runner = runpy.run_path(str(Path(__file__).with_name("build_preview.py")))


class Build(unittest.TestCase):
    def test_exact(self):
        parts = [b"<title>", b"Report</title>"]
        suite = b"""const fs=require('node:fs'),assert=require('node:assert/strict');
assert.equal(fs.readFileSync('index.html','utf8'),'<title>Report</title>');
assert.equal(fs.readFileSync('brief/task-2.md','utf8'),'Guide');
assert.throws(()=>fs.writeFileSync('extra','x'));
console.log('[1,2]');"""

        def run(script, data=parts, pin=suite):
            return runner["build"](data, script, [b"Title", b"Guide"],
                                   expected_html=runner["digest"](b"".join(parts)),
                                   expected_suite=runner["digest"](pin), expected_counts=[1, 2])

        result = run(suite)
        self.assertEqual([c["passed"] for c in result["checks"]], [1, 2])
        self.assertEqual(result["html"], "<title>Report</title>")
        with self.assertRaises(ValueError):
            run(suite, [b"changed"])
        with self.assertRaises(ValueError):
            run(b"changed")
        for bad in [b"console.log('[1]')", b"console.log('[true,2]')", b"console.log('[1,0]')", b""]:
            with self.assertRaises(ValueError):
                run(bad, pin=bad)
        failure = b"console.log('[1,2]');process.exit(1)"
        with self.assertRaises(subprocess.CalledProcessError):
            run(failure, pin=failure)


if __name__ == "__main__":
    unittest.main()
