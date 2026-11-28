#!/usr/bin/env python3
"""Hosted-only disposable OS account/PAM/HTTPS fixtures. Never use owner passwords."""
import contextlib
import http.client
import json
import os
from pathlib import Path
import secrets
import select
import shutil
import signal
import socket
import ssl
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("WEB_BIN", ROOT / "target/debug/atomos-web")).resolve()
TASKD = Path(os.environ.get("TASKD_BIN", ROOT / "target/debug/atomos-taskd")).resolve()
USER = "atomos-web-fixture"
POLICY = Path("/etc/pam.d/atomos-web")
PASSWORD = secrets.token_hex(24)
ADMIN = ["sudo", "-n"]


def admin(*args, data=None):
    return subprocess.run(ADMIN + list(args), input=data, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)


class Fixture:
    def __init__(self, allow=None, bind="127.0.0.1", store=None):
        self.temp = tempfile.TemporaryDirectory(prefix="atomos-web-fixture-")
        self.directory = Path(self.temp.name)
        self.directory.chmod(0o700)
        # Exercise the release binaries from the disposable owner's directory,
        # independent of runner-home traversal permissions.
        self.bin = self.directory / "atomos-web"
        self.taskd = self.directory / "atomos-taskd"
        shutil.copyfile(BIN, self.bin)
        shutil.copyfile(TASKD, self.taskd)
        self.bin.chmod(0o700)
        self.taskd.chmod(0o700)
        self.cert = self.directory / "cert.pem"
        self.key = self.directory / "key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-sha256",
                        "-nodes", "-days", "1", "-subj", "/CN=localhost", "-addext",
                        "subjectAltName=DNS:localhost", "-addext", "basicConstraints=critical,CA:FALSE",
                        "-keyout", str(self.key), "-out", str(self.cert)],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.cert.chmod(0o600)
        self.key.chmod(0o600)
        family = socket.AF_INET6 if ":" in bind else socket.AF_INET
        with socket.socket(family) as reserve:
            reserve.bind((bind, 0))
            self.port = reserve.getsockname()[1]
        self.bind = bind
        self.host = "localhost:" + str(self.port)
        self.origin = "https://" + self.host
        self.store = store or self.directory / "store"
        self.config = self.directory / "config.json"
        self.config.write_text(json.dumps(dict(bind=(f"[{bind}]" if ":" in bind else bind) + ":" + str(self.port),
            host=self.host, allow=allow or ([bind + "/128"] if ":" in bind else [bind + "/32"]),
            owner=USER, store=str(self.store), cert=str(self.cert), key=str(self.key), delay=500)))
        self.config.chmod(0o600)
        self.context = ssl.create_default_context(cadata=self.cert.read_text())
        self.closed = False
        admin("chown", "-R", USER + ":" + USER, str(self.directory))
        if store is None:
            result = subprocess.run(ADMIN + ["-u", USER, "--", str(self.taskd), "--store", str(self.store),
                "--owner", USER, "--init-bytes", str(1024 * 1024)], input="", text=True,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=10)
            if result.returncode != 0:
                category = "permission" if "permission" in result.stderr.lower() else "startup"
                admin("chown", "-R", str(os.getuid()) + ":" + str(os.getgid()), str(self.directory))
                self.temp.cleanup()
                self.closed = True
                raise AssertionError(f"fixture store init failed: exit={result.returncode} category={category}")
        self.process = None
        try:
            self.start()
        except BaseException:
            self.close()
            raise

    def start(self):
        self.process = subprocess.Popen(ADMIN + ["-u", USER, "--", str(self.bin), "--config", str(self.config)],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            start_new_session=True, text=True)
        readable, _, _ = select.select([self.process.stdout], [], [], 8)
        assert readable and self.process.stdout.readline().strip() == "READY synthetic=1 https=1 pam=1", "fixture readiness failed"

    def stop(self, sig=signal.SIGTERM):
        if self.process and self.process.poll() is None:
            os.killpg(self.process.pid, sig)
            self.process.wait(timeout=6)
        if self.process:
            for stream in (self.process.stdout, self.process.stderr):
                stream.close()

    def close(self):
        if self.closed:
            return
        self.stop()
        # All paths are under this freshly created fixture directory.
        admin("chown", "-R", str(os.getuid()) + ":" + str(os.getgid()), str(self.directory))
        self.temp.cleanup()
        self.closed = True

    def request(self, method, path, data=None, cookie=None, csrf=None, extra=None):
        connection = http.client.HTTPSConnection(self.bind, self.port, context=self.context, timeout=8)
        # Verify certificate against its DNS SAN while connecting to a numeric loopback address.
        raw = socket.create_connection((self.bind, self.port), timeout=8)
        connection.sock = self.context.wrap_socket(raw, server_hostname="localhost")
        headers = {"Host": self.host}
        if method == "POST":
            headers.update({"Origin": self.origin, "Content-Type": "application/json"})
        if cookie:
            headers["Cookie"] = cookie
        if csrf:
            headers["X-AtomOS-CSRF"] = csrf
        headers.update(extra or {})
        connection.request(method, path, body=json.dumps(data) if data is not None else None, headers=headers)
        response = connection.getresponse()
        body = response.read()
        result = response.status, dict(response.getheaders()), body
        connection.close()
        return result

    def login(self, password=PASSWORD, username=USER):
        code, headers, body = self.request("POST", "/api/login", dict(username=username, password=password))
        if code != 200:
            return code, None, None
        return code, headers["set-cookie"].split(";")[0], json.loads(body)["csrf"]


class PamHttpsTests(unittest.TestCase):
    def setUp(self):
        self.f = Fixture()

    def tearDown(self):
        self.f.close()

    def test_real_pam_owner_cookie_and_rejected_password(self):
        self.assertEqual(self.f.login(password="wrong-fixture-password")[0], 401)
        self.assertEqual(self.f.login(username="root")[0], 401)
        code, cookie, csrf = self.f.login()
        self.assertEqual(code, 200)
        status, headers, body = self.f.request("GET", "/api/session", cookie=cookie)
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(body)["csrf"], csrf)
        self.assertNotIn(PASSWORD.encode(), body)
        self.assertEqual(headers["cache-control"], "no-store")

    def test_account_lock_and_password_expiry_are_rejected(self):
        admin("usermod", "-L", USER)
        try:
            self.assertEqual(self.f.login()[0], 401)
        finally:
            admin("usermod", "-U", USER)
        admin("chage", "-d", "0", USER)
        try:
            self.assertEqual(self.f.login()[0], 401)
        finally:
            admin("chage", "-d", time.strftime("%Y-%m-%d"), USER)

    def test_identity_disconnect_restart_and_session_invalidation(self):
        _, cookie, csrf = self.f.login()
        self.assertIsNotNone(cookie)
        input_ = dict(key="stable-fixture-key", goal="<script>private fixture label</script>")
        code, _, body = self.f.request("POST", "/api/tasks", input_, cookie, csrf)
        self.assertEqual(code, 200)
        task = json.loads(body)
        self.f.stop()
        self.f.start()
        self.assertEqual(self.f.request("GET", "/api/session", cookie=cookie)[0], 401)
        _, cookie, csrf = self.f.login()
        code, _, body = self.f.request("POST", "/api/tasks", input_, cookie, csrf)
        self.assertEqual(code, 200)
        self.assertEqual(json.loads(body)["id"], task["id"])
        self.assertEqual(self.f.request("POST", "/api/tasks", dict(key=input_["key"], goal="different"), cookie, csrf)[0], 409)
        self.assertEqual(self.f.request("GET", "/api/events?after=0", cookie=cookie)[0], 200)

    def test_cross_site_host_csrf_and_unauthenticated_stream_rejected(self):
        self.assertEqual(self.f.request("GET", "/api/events?after=0")[0], 401)
        _, cookie, csrf = self.f.login()
        task = dict(key="denied", goal="fixture")
        for extra, token in [({"Origin": "https://other.invalid"}, csrf),
                             ({"Host": "other.invalid"}, csrf), ({}, None),
                             ({"Sec-Fetch-Site": "cross-site"}, csrf),
                             ({"X-Forwarded-For": "127.0.0.1"}, csrf)]:
            self.assertEqual(self.f.request("POST", "/api/tasks", task, cookie, token, extra)[0], 403)
        _, _, body = self.f.request("GET", "/api/events?after=0", cookie=cookie)
        self.assertEqual(json.loads(body)["events"], [])

    def test_http_and_untrusted_certificate_are_not_accepted(self):
        with socket.create_connection((self.f.bind, self.f.port), timeout=5) as raw:
            raw.sendall(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            with contextlib.suppress(ConnectionError, ssl.SSLError):
                self.assertNotIn(b"200 OK", raw.recv(256))
        context = ssl.create_default_context()
        with socket.create_connection((self.f.bind, self.f.port), timeout=5) as raw:
            with self.assertRaises(ssl.SSLCertVerificationError):
                context.wrap_socket(raw, server_hostname="localhost")

    def test_ipv6_allowed_and_outside_cidr_denied_before_tls(self):
        self.f.close()
        self.f = Fixture(allow=["::1/128"], bind="::1")
        self.assertEqual(self.f.login()[0], 200)
        self.f.close()
        self.f = Fixture(allow=["127.0.0.1/32"])
        raw = socket.socket()
        raw.settimeout(3)
        raw.bind(("127.0.0.2", 0))
        raw.connect(("127.0.0.1", self.f.port))
        with self.assertRaises((ssl.SSLError, ConnectionError, OSError)):
            self.f.context.wrap_socket(raw, server_hostname="localhost")
        raw.close()

    def test_cancel_30_trials_no_effect_after_ack(self):
        _, cookie, csrf = self.f.login()
        samples = []
        for n in range(30):
            code, _, body = self.f.request("POST", "/api/tasks", dict(key=f"cancel-{n}", goal="fixture"), cookie, csrf)
            self.assertEqual(code, 200)
            id_ = json.loads(body)["id"]
            start = time.monotonic()
            code, _, body = self.f.request("POST", f"/api/task/{id_}/cancel", {}, cookie, csrf)
            samples.append(time.monotonic() - start)
            self.assertEqual((code, json.loads(body)["state"]), (200, "cancelled"))
        self.assertLess(sorted(samples)[28], 1)
        time.sleep(.6)
        self.f.stop()
        # Read-only independent inspection, using only the synthetic fixture.
        code = "import sqlite3,sys; c=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True); print(c.execute('SELECT coalesce(sum(value),0) FROM counter').fetchone()[0])"
        result = subprocess.run(ADMIN + ["-u", USER, "--", "python3", "-c", code, str(self.f.store / "tasks.db")],
                                check=True, capture_output=True, text=True)
        self.assertEqual(result.stdout.strip(), "0")


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.getuid() == 0:
        raise SystemExit("Hosted disposable-account test only; do not run against owner accounts.")
    if POLICY.exists():
        raise SystemExit("Refusing to replace an existing PAM policy.")
    created = installed = False
    try:
        admin("useradd", "--no-create-home", "--user-group", "--shell", "/usr/sbin/nologin", USER)
        created = True
        admin("chpasswd", data=USER + ":" + PASSWORD + "\n")
        admin("install", "-o", "root", "-g", "root", "-m", "0644", str(ROOT / "deploy/atomos-web.pam"), str(POLICY))
        installed = True
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(PamHttpsTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        if result.wasSuccessful() and os.environ.get("WEB_BROWSER_TEST") == "1":
            browser_check()
        return 0 if result.wasSuccessful() else 1
    finally:
        if installed and POLICY.read_bytes() == (ROOT / "deploy/atomos-web.pam").read_bytes():
            admin("rm", "--", str(POLICY))
        if created:
            admin("userdel", USER)


def browser_check():
    from playwright.sync_api import sync_playwright, expect
    fixture = Fixture()
    try:
        with sync_playwright() as p:
            browser = p.chromium.launch()
            page = browser.new_page(ignore_https_errors=True)
            external = []
            page.on("request", lambda r: external.append(r.url) if not r.url.startswith(fixture.origin + "/") else None)
            page.goto(fixture.origin)
            page.get_by_label("Username", exact=True).fill(USER)
            page.get_by_label("Password", exact=True).fill(PASSWORD)
            page.get_by_role("button", name="Sign in", exact=True).click()
            page.wait_for_selector("#workspace:not([hidden])")
            page.get_by_label("What would you like to do?").fill("<script>fixture label</script>")
            page.get_by_role("button", name="Submit test task").click()
            expect(page.locator("#message")).to_contain_text("accepted and saved")
            page.reload()
            page.wait_for_selector(".task")
            page.get_by_text("completed", exact=True).first.wait_for()
            page.get_by_role("button", name="Inspect", exact=True).first.click()
            expect(page.locator(".task").first).to_contain_text("Fixture verified")
            assert not page.locator("#tasks script").count()
            assert not external, "Browser made an unexpected external request"
            assert page.locator("#password").input_value() == ""
            page.screenshot(path="web-desktop.png", full_page=True)
            page.set_viewport_size({"width": 390, "height": 844})
            page.screenshot(path="web-mobile.png", full_page=True)
            # Locator geometry avoids unsafe-eval and checks every visible box.
            for element in page.locator("body *:visible").all():
                box = element.bounding_box()
                if box:
                    assert box["x"] >= -1 and box["x"] + box["width"] <= 391, "Mobile content overflows viewport"
            page.get_by_role("button", name="Sign out", exact=True).click()
            page.wait_for_selector("#login-panel:not([hidden])")
            browser.close()
            print("PASS: real Chromium login, submit, reload, inspect, local assets, mobile layout and logout")
    finally:
        fixture.close()


if __name__ == "__main__":
    raise SystemExit(main())
