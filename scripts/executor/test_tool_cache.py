"""No live download. Verify automatic installation, failure and cache behavior."""
from dataclasses import replace
import hashlib
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from isolation import offline_account
from tool_cache import Tool, ensure


class Response(io.BytesIO):
    status = 200

    def getheader(self, key):
        if key == "Content-Length":
            return str(len(self.getvalue()))


class Tools(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.cache = Path(temp.name)
        self.data = b"\x7fELF" + bytes(300)
        self.pin = Tool("compiler", hashlib.sha256(self.data).hexdigest(), len(self.data),
                        "https://releases.example.invalid/bin/compiler")

    @patch("tool_cache.http.client.HTTPSConnection")
    def test_missing_reuse_and_tamper(self, connect):
        with self.assertRaises(FileNotFoundError):
            ensure(self.cache, self.pin)
        connect.assert_not_called()
        conn = connect.return_value
        conn.getresponse.return_value = Response(self.data)
        path, installed = ensure(self.cache, self.pin, offline=False)
        self.assertTrue(installed)
        self.assertEqual(path.stat().st_mode & 0o777, 0o500)
        self.assertEqual(ensure(self.cache, self.pin, offline=False), (path, False))
        path.chmod(0o700)
        path.write_bytes(bytes(len(self.data)))
        with self.assertRaises(ValueError):
            ensure(self.cache, self.pin, offline=False)
        connect.assert_called_once_with("releases.example.invalid", timeout=20)
        conn.request.assert_called_once_with("GET", "/bin/compiler", headers={"Accept-Encoding": "identity"})

    @patch("tool_cache.http.client.HTTPSConnection")
    def test_refusal(self, connect):
        for url in ["http://example.invalid/bin", "https://example.invalid:123/bin",
                    "https://name@example.invalid/bin", "file:///etc/config"]:
            with self.assertRaises(ValueError):
                ensure(self.cache, replace(self.pin, url=url), offline=False)
        connect.assert_not_called()
        for status, data in [(302, self.data), (200, self.data[:-1]), (200, self.data + b"!"),
                             (200, self.data[:-1] + b"!")]:
            response = Response(data)
            response.status = status
            connect.return_value.getresponse.return_value = response
            with self.assertRaises(ValueError):
                ensure(self.cache, self.pin, offline=False)
            self.assertFalse(list(self.cache.iterdir()))


if __name__ == "__main__":
    if not sys.flags.isolated or not os.getuid():
        sys.exit("Run as an unprivileged user with python3 -I -B")
    offline_account()
    unittest.main()
