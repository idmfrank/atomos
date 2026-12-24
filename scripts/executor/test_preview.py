"""Run with Internet sockets denied, disposable storage and an external file size limit."""
import runpy
import subprocess
import unittest
from pathlib import Path

runner = runpy.run_path(str(Path(__file__).with_name("build_preview.py")))


class Build(unittest.TestCase):
    def test_screenshot(self):
        import zlib
        def chunk(kind, body):
            return (len(body).to_bytes(4, "big") + kind + body
                    + zlib.crc32(kind+body).to_bytes(4, "big"))
        start = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR",bytes.fromhex("00000001000000010802000000"))
        end = chunk(b"IDAT", zlib.compress(b"\0\x10\x20\x30")) + chunk(b"IEND", b"")
        raw = start+end
        pin = runner["digest"](raw)
        def submit(data, expected):
            return runner["build"]([b"ok"],b"console.log('[1]')",[b"doc"],
                expected_html=runner["digest"](b"ok"),expected_suite=runner["digest"](b"console.log('[1]')"),
                expected_counts=[1],screenshot=data,expected_screenshot=expected)
        self.assertEqual(submit(raw,pin)["screenshot"],dict(png_hex=raw.hex(),sha256=pin))
        with self.assertRaises(ValueError):
            submit(raw,None)
        for bad in (start,raw+b"trailing",start+chunk(b"tEXt",b"private")+end,
                    raw[:-1]+b"x",start+chunk(b"IDAT",zlib.compress(b"bad"))+end[-12:]):
            with self.assertRaises(ValueError):
                runner["checked_picture"](bad,runner["digest"](bad))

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
