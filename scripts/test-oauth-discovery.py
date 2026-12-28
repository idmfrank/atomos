"""Disposable OAuth issuer, accepted private sockets and the real discovery binaries."""
import base64
import contextlib
import hashlib
import http.client
import json
import os
from pathlib import Path
import runpy
import secrets
import socket
import subprocess as sp
import sys
import tempfile
import threading
import time
from types import SimpleNamespace
from urllib.parse import parse_qs, urlencode, urlsplit

from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.hazmat.primitives import serialization
import jwt
from oauthlib.oauth2 import RequestValidator, WebApplicationServer

HERE = Path(__file__).resolve().parent
fixture = runpy.run_path(str(HERE / "test-private-discovery.py"))
rpc, call = fixture["rpc"], fixture["call"]
binary = Path(os.environ["ATOMOS_DISCOVERY_BIN"]).resolve(strict=True)
adapter = HERE / "executor" / "mcp_resource.py"
client = Path(os.environ["ATOMOS_TUNNEL_CLIENT"]).resolve(strict=True)
UID = os.getuid()
ISSUER = "https://identity.example.org"
RESOURCE = "https://resource.example.org/mcp"
REDIRECT = "https://client.example.org/callback"
SCOPE = "projects:read"
init = rpc("initialize", fixture["INIT"])
listing = rpc("tools/list")


class Issuer(RequestValidator):
    """In-memory test authority. Nothing here is part of the service."""
    expected_scope = SCOPE

    def __init__(self):
        self.key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
        self.client = SimpleNamespace(client_id="test-client")
        self.codes = {}

    def sign(self, kid="one", typ="at+jwt", key=None, **changes):
        now = int(time.time())
        data = dict(iss=ISSUER, sub="owner", aud=RESOURCE, exp=now+300, iat=now,
                    jti="example", client_id=self.client.client_id, scope=SCOPE)
        return jwt.encode(data | changes, key or self.key, algorithm="RS256",
                          headers=dict(kid=kid, typ=typ))

    def save_authorization_code(self, client_id, code, request):
        assert request.resource == RESOURCE and request.code_challenge_method == "S256"
        self.codes[code["code"]] = request.code_challenge

    def validate_client_id(self, client_id, request):
        request.client = self.client
        return client_id == self.client.client_id

    def authenticate_client_id(self, client_id, request):
        return self.validate_client_id(client_id, request)

    def client_authentication_required(self, request):
        return False

    def validate_redirect_uri(self, client_id, redirect_uri, request):
        return redirect_uri == REDIRECT

    def validate_response_type(self, client_id, response_type, client, request):
        return response_type == "code"

    def validate_grant_type(self, client_id, grant_type, client, request):
        return grant_type == "authorization_code"

    def validate_scopes(self, client_id, scopes, client, request):
        return scopes == [SCOPE]

    def validate_code(self, client_id, code, client, request):
        request.user = "owner"
        request.scopes = [SCOPE]
        return request.resource == RESOURCE and code in self.codes

    def get_code_challenge(self, code, request):
        return self.codes[code]

    def get_code_challenge_method(self, code, request):
        return "S256"

    def confirm_redirect_uri(self, client_id, code, redirect_uri, client, request):
        return redirect_uri == REDIRECT

    def invalidate_authorization_code(self, client_id, code, request):
        del self.codes[code]

    def is_pkce_required(self, client_id, request):
        return True

    def save_bearer_token(self, token, request):
        assert request.user == "owner" and request.scopes == [SCOPE]

    def exchange(self, metadata, *, server=None, credentials=None):
        # Simulate a client using only the advertised permissions.
        scope = " ".join(metadata["scopes_supported"])
        assert metadata == dict(resource=RESOURCE, authorization_servers=[ISSUER],
                                scopes_supported=self.expected_scope.split(), bearer_methods_supported=["header"])
        server = server or WebApplicationServer(
            self, token_generator=lambda req: self.sign(sub=req.user),
            refresh_token_generator=lambda _: secrets.token_urlsafe(48))
        verifier = secrets.token_urlsafe(48)
        challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=")
        common = dict(client_id=self.client.client_id, redirect_uri=REDIRECT, resource=metadata["resource"])
        client_auth = credentials or {}
        state = secrets.token_urlsafe(20)
        uri = ISSUER + "/authorize?" + urlencode(dict(common, response_type="code", scope=scope,
                                                      code_challenge=challenge, state=state,
                                                      code_challenge_method="S256"))
        scopes, credentials = server.validate_authorization_request(uri)
        headers, _, _ = server.create_authorization_response(uri, scopes=scopes, credentials=credentials)
        callback = parse_qs(urlsplit(headers["Location"]).query)
        assert callback["state"] == [state]

        def redeem(proof):
            data = dict(common, grant_type="authorization_code", code=callback["code"][0], code_verifier=proof)
            _, reply, status = server.create_token_response(ISSUER + "/token", body=urlencode(data | client_auth))
            return status, json.loads(reply)

        assert redeem(secrets.token_urlsafe(48))[0] == 400
        status, answer = redeem(verifier)
        assert status == 200 and redeem(verifier)[0] == 400
        return answer["access_token"]


@contextlib.contextmanager
def resource(home, case):
    path = home / "resource.sock"
    done = threading.Event()
    errors = []
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(path))
        server.listen(8)
        server.settimeout(.1)

        def run():
            try:
                while not done.is_set():
                    try:
                        conn, _ = server.accept()
                    except TimeoutError:
                        continue
                    with conn:
                        proc = sp.run([sys.executable, "-I", "-B", adapter, str(case.tunnel_uid),
                                       home / "policy", binary, home / "reader.sock", str(UID),
                                       *([case.writer] if hasattr(case, "writer") else [])],
                                      cwd=home, env={}, timeout=12, stdin=conn, capture_output=True)
                        assert not proc.stderr and not proc.stdout
            except Exception as exc:
                errors.append(exc)
        thread = threading.Thread(target=run)
        thread.start()
        try:
            yield path
        finally:
            done.set()
            thread.join(14)
            assert not thread.is_alive() and not errors, errors
            path.unlink()


def send(path, body=None, token=None, route="/mcp", extra=None, verb=None):
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
    if token:
        headers["Authorization"] = "Bearer " + token
    with contextlib.closing(http.client.HTTPConnection("localhost")) as con:
        con.sock = socket.socket(socket.AF_UNIX)
        con.sock.settimeout(12)
        con.sock.connect(str(path))
        con.request(verb or ("GET" if body is None else "POST"), route, body, headers | (extra or {}))
        response = con.getresponse()
        data = response.read(16384)
        if data.startswith((b"data:", b"event:")):
            data = next(line[5:] for line in data.splitlines() if line.startswith(b"data:"))
        return response.status, response.headers, json.loads(data) if data else None


def through_proxy(home, path, token, expected, scope=SCOPE, progress=None, intake=None):
    info, ingress = home / "ready", home / "proxy.sock"
    cmd = [client, "dev", "proxy", "--duration", "45s", "--listen-unix-socket", ingress,
           "--url-file", info, "--mcp-server-url", f"channel=main,url=http://localhost/mcp,unix-socket={path}"]
    env = {"PATH": "/usr/bin:/bin", "HOME": str(home)}
    with sp.Popen(cmd, cwd=home, env=env, stdin=sp.DEVNULL, stdout=sp.DEVNULL,
                  stderr=sp.DEVNULL) as proc:
        try:
            for _ in range(160):
                if info.exists() and info.stat().st_size or proc.poll() is not None:
                    break
                time.sleep(.1)
            cfg = json.loads(info.read_bytes())
            assert cfg["control_plane_transport"] == "unix" and cfg["mcp_unix_socket"] == str(ingress)
            headers = {}

            def request(body, credential=token):
                status, head, result = send(ingress, body, credential, cfg["mcp_url_path"], headers)
                if head.get("Mcp-Session-Id"):
                    headers["Mcp-Session-Id"] = head["Mcp-Session-Id"]
                return status, result

            status, hello = request(init)
            assert status == 200 and "result" in hello, status
            headers["MCP-Protocol-Version"] = hello["result"]["protocolVersion"]
            assert request(rpc("notifications/initialized", {}, None))[0] in (200, 202, 204)
            catalog = request(listing)[1]
            if intake is not None:
                intake(request, catalog["result"]["tools"])
            elif progress is None:
                fixture["check_tools"](catalog)
            else:
                tools = catalog["result"]["tools"]
                assert [t["name"] for t in tools] == ["health", "list_projects", "get_project_status"]
                assert all(t["annotations"]["readOnlyHint"] and not t["inputSchema"]["additionalProperties"]
                           for t in tools)
                result = fixture["result"](request(call("get_project_status", project_id=progress))[1])
                assert result["project_id"] == progress and result["progress"]["total"] == 18
                assert len(result["tasks"]) == 16 and "Private" not in json.dumps(result)
            for tool in catalog["result"]["tools"]:
                expected_scopes = scope.split()
                if intake is not None:
                    n = {"start_planning": 3, "answer_clarification": 3, "approve_work": 4}.get(
                        tool["name"], 1 if tool["annotations"]["readOnlyHint"] else 2)
                    expected_scopes = expected_scopes[:n] + ["offline_access"]
                    if tool["name"] in ("get_task_status", "get_task_result", "cancel_task"):
                        expected_scopes.insert(-1, "projects:results")
                        if tool["name"] == "cancel_task":
                            expected_scopes.insert(-1, "projects:cancel")
                assert tool["securitySchemes"] == tool["_meta"]["securitySchemes"] == [
                    dict(type="oauth2", scopes=expected_scopes)]
            assert fixture["result"](request(call("health"))[1])["ready"]
            assert fixture["result"](request(call("list_projects"))[1]) == expected
            assert "error" in request(call("submit_task"))[1]
            assert request(call("list_projects"), None)[0] == 401
            assert request(call("health"), "untrusted")[0] == 401
            status, challenge, _ = send(ingress, init, None, cfg["mcp_url_path"])
            assert status == 401 and "resource_metadata=" in challenge.get("WWW-Authenticate", "")
            assert f'scope="{scope}"' in challenge["WWW-Authenticate"]
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=8)
            except sp.TimeoutExpired:
                proc.kill()


class OAuth(fixture["Work"]):
    def runTest(self):
        issuer = Issuer()
        public = issuer.key.public_key().public_bytes(
            serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo).decode()
        expected = dict(projects=[dict(name="Reading", id=self.child)])
        self.tunnel_uid = self.peer = UID
        self.scope = [self.child+"@0"]
        self.connections = 0
        self.revoke = None

        def fingerprint():
            return [hashlib.sha256((self.root / f).read_bytes()).digest()
                    for f in ("projects.db", "history.guard")]

        def before_read():
            if self.revoke:
                self.revoke()

        before = fingerprint()
        with tempfile.TemporaryDirectory() as d, fixture["serving"](Path(d)/"reader.sock", self, before_read):
            home = Path(d)

            def configure(**changes):
                values = dict(issuer=ISSUER, resource=RESOURCE, subject="owner", client_id="test-client",
                              kid="one", public_key=public, revoked=[], valid_from=1)
                (home/"next").write_text(json.dumps(values | changes))
                (home/"next").replace(home/"policy")

            configure()
            with resource(home, self) as path:
                for route in ("/.well-known/oauth-protected-resource/mcp",
                              "/.well-known/oauth-protected-resource"):
                    status, headers, meta = send(path, route=route)
                    assert status == 200 and headers["Cache-Control"] == "no-store"
                status, headers, _ = send(path, init)
                assert status == 401 and 'resource_metadata="http://localhost/.well-known/' in headers["WWW-Authenticate"]
                assert meta["scopes_supported"] == [SCOPE]
                assert headers["WWW-Authenticate"].endswith('scope="projects:read"')
                token = issuer.exchange(meta)
                with socket.socket(socket.AF_UNIX) as raw:
                    raw.settimeout(5)
                    raw.connect(str(path))
                    raw.sendall(b"POST /mcp HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer invalid\r\n"
                                b"Authorization: Bearer " + token.encode() + b"\r\nContent-Length: 0\r\n\r\n")
                    assert raw.recv(512).startswith(b"HTTP/1.1 400")
                for field, val in (("Content-Length", "16385"), ("Transfer-Encoding", "chunked")):
                    assert send(path, init, token, extra={field: val})[0] == 400
                assert send(path, rpc("tools/call", {"name":"health", "_meta":{"sub":"owner"}}))[0] == 401
                print("PASS OAuth code and S256 exchange, wrong verifier and replay denied", flush=True)
                for changes in [dict(sub="other"), dict(client_id="other"), dict(iss=ISSUER+"/other"),
                                dict(aud="different"), dict(aud=[RESOURCE, "another"]), dict(exp=1),
                                dict(nbf=int(time.time())+60), dict(exp=int(time.time())+960),
                                dict(kid="two"), dict(typ="JWT"), dict(key=Issuer().key), dict(jti="")]:
                    assert send(path, call("health"), issuer.sign(**changes))[0] == 401
                for scope in ("", "tasks:write", SCOPE+" admin"):
                    assert send(path, init, issuer.sign(scope=scope))[0] == 403
                for msg in (init, listing, call("list_projects")):
                    assert send(path, msg)[0] == 401
                assert send(path, init, token, extra={"Origin": "https://untrusted.example"})[0] == 403
                assert send(path, init, token, extra={"MCP-Protocol-Version": "unknown"})[0] == 400
                assert send(path, listing, token, "/mcp?access_token=x")[0] == 404
                assert send(path, init, token, extra={"Content-Type": "text/plain"})[0] == 415
                assert send(path, b'{}{}', token)[0] == 400
                assert send(path, b'{"id":1,"id":2}', token)[0] == 400
                assert send(path, token=token)[0] == 405
                assert self.connections == 0
                assert send(path, init, token)[2]["result"]["protocolVersion"] == fixture["INIT"]["protocolVersion"]
                assert send(path, rpc("notifications/initialized", {}, None), token)[0] == 202
                response = send(path, listing, token)[2]
                fixture["check_tools"](response)
                for tool in response["result"]["tools"]:
                    assert tool["securitySchemes"] == tool["_meta"]["securitySchemes"] == [
                        dict(type="oauth2", scopes=[SCOPE])]
                for msg in (call("submit_task"), call("sudo"), call("list_projects", project=self.other)):
                    assert "error" in send(path, msg, token)[2]
                assert self.connections == 0
                assert fixture["result"](send(path, call("health"), token)[2])["ready"]
                assert fixture["result"](send(path, call("list_projects"), token)[2]) == expected
                assert self.connections == 2
                configure(subject="other")
                assert send(path, call("list_projects"), token)[0] == 401
                configure(revoked=["example"])
                assert send(path, call("health"), token)[0] == 401
                configure(valid_from=int(time.time())+1)
                assert send(path, call("health"), token)[0] == 401
                configure()
                (home/"policy").chmod(0o666)
                assert send(path, call("health"), token)[0] == 503
                (home/"policy").unlink()
                assert send(path, call("health"), token)[0] == 503
                configure()
                assert self.connections == 2
                print("PASS owner, audience, issuer, client, scope, time, policy, write and revocation checks", flush=True)
                self.revoke = lambda: configure(revoked=["example"])
                status, _, body = send(path, call("list_projects"), token)
                assert status == 401 and body is None and self.connections == 3
                self.revoke = None
                configure()
                self.scope = [self.child+"@1"]
                denied = send(path, call("list_projects"), token)[2]["result"]
                assert denied["isError"] and "structuredContent" not in denied
                self.scope = [self.child+"@0"]
                self.tunnel_uid = UID + 1
                try:
                    send(path, call("health"), token)
                except (ConnectionResetError, http.client.RemoteDisconnected):
                    pass
                else:
                    raise AssertionError("unexpected peer accepted")
                assert self.connections == 4
                self.tunnel_uid = UID
                print("PASS in-flight revocation, stale selection and wrong local peer", flush=True)
                through_proxy(home, path, token, expected)
                print("PASS official local tunnel proxy and authenticated discovery", flush=True)
        assert fingerprint() == before
        print("PASS unchanged disposable catalog and guard")


if __name__ == "__main__":
    assert UID and sys.flags.isolated and __debug__
    os.umask(0o077)
    OAuth().debug()
