"""No live client or issuer. Exercise renewal against real disposable readers."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import secrets
import subprocess as sp
import sys
import tempfile
import time
from urllib.parse import urlencode

from cryptography.hazmat.primitives import serialization
from oauthlib.oauth2 import WebApplicationServer

oauth = runpy.run_path(str(Path(__file__).with_name("test-oauth-discovery.py")))
fixture = oauth["fixture"]
resource, send, call = oauth["resource"], oauth["send"], oauth["call"]
SCOPE, RESOURCE = oauth["SCOPE"], oauth["RESOURCE"]
OFFLINE = SCOPE + " offline_access"


class Rotating(oauth["Issuer"]):
    """A single confidential client and one disposable refresh family."""

    expected_scope = OFFLINE

    def __init__(self):
        super().__init__()
        self.secret = secrets.token_urlsafe()
        self.current = None
        self.spent = set()
        self.server = WebApplicationServer(self, token_generator=self.issue,
                                           refresh_token_generator=lambda _: secrets.token_urlsafe(48))
        self.server.refresh_grant.issue_new_refresh_tokens = True

    def issue(self, request):
        life = 4 if request.grant_type == "authorization_code" else 300
        self.expires = int(time.time()) + life
        return self.sign(sub=request.user, scope=" ".join(request.scopes),
                         exp=self.expires, jti=secrets.token_hex(12))

    def client_authentication_required(self, request):
        return True

    def authenticate_client(self, request):
        return (request.client_secret == self.secret
                and self.validate_client_id(request.client_id, request))

    def validate_grant_type(self, client_id, grant_type, client, request):
        return grant_type in ("authorization_code", "refresh_token")

    def validate_scopes(self, client_id, scopes, client, request):
        return scopes == OFFLINE.split()

    def validate_code(self, client_id, code, client, request):
        valid = super().validate_code(client_id, code, client, request)
        request.scopes = OFFLINE.split()
        return valid

    def save_bearer_token(self, token, request):
        assert request.user == "owner" and request.scopes == OFFLINE.split()
        if self.current:
            self.spent.add(self.current)
        self.current = token["refresh_token"]
        assert self.current and self.current not in self.spent

    def validate_refresh_token(self, refresh_token, client, request):
        if refresh_token in self.spent:
            self.current = None
        request.user = "owner"
        return request.resource == RESOURCE and refresh_token == self.current and bool(refresh_token)

    def get_original_scopes(self, refresh_token, request):
        return OFFLINE.split()

    def refresh(self, credential, expected=200, **changes):
        args = dict(grant_type="refresh_token", refresh_token=credential, resource=RESOURCE,
                    client_id=self.client.client_id, client_secret=self.secret)
        _, data, code = self.server.create_token_response(
            oauth["ISSUER"] + "/token", body=urlencode(args | changes))
        assert code == expected, code
        obj = json.loads(data)
        if expected != 200:
            assert "access_token" not in obj and "refresh_token" not in obj
            return None
        assert obj["refresh_token"] == self.current != credential
        return obj["access_token"]


class Selection(fixture["Work"]):
    def review(self, *ids, ok=True):
        result = sp.run([self.projects_binary(), "--discovery-review", self.project, *ids],
                        env={}, cwd=self.root, stdin=sp.DEVNULL, capture_output=True, timeout=9)
        assert (result.returncode == 0) == ok
        if not ok:
            assert not result.stdout
            return
        return json.loads(result.stdout)

    def runTest(self):
        issuer = Rotating()
        self.peer = self.tunnel_uid = os.getuid()
        self.connections = 0
        self.reader_mode = "--discovery-selected"
        expected = dict(projects=[dict(name="Reading", id=self.child)])
        review = self.review(self.child)
        self.scope = [self.child + "@0"]
        assert review == dict(anchor=self.project, selection=self.scope, **expected)
        for ids in ([], [self.other], [self.child, self.child], [self.child] * 9):
            self.review(*ids, ok=False)
        public = issuer.key.public_key().public_bytes(
            serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo).decode()
        policy = dict(issuer=oauth["ISSUER"], resource=RESOURCE, subject="owner",
                      client_id=issuer.client.client_id, kid="one", public_key=public,
                      revoked=[], valid_from=int(time.time()) - 1)
        grant = dict(anchor=self.project, selection=self.scope,
                     expires_at=int(time.time()) + 600, renewable=True)

        def configure(value=grant, **changes):
            config = dict(policy, **changes)
            if value is not None:
                config["grant"] = value
            (home/"next").write_text(json.dumps(config))
            (home/"next").replace(home/"policy")

        def select(**changes):
            cfg = dict(anchor=self.project, selection=self.scope, expires_at=grant["expires_at"])
            self.selection_file.write_text(json.dumps(cfg | changes))

        def fingerprint():
            return [hashlib.sha256((self.root / f).read_bytes()).digest()
                    for f in ("projects.db", "history.guard")]

        def withdraw():
            if self.withdraw:
                configure(dict(grant, selection=[self.project+"@0"]))

        self.withdraw = False
        before = fingerprint()
        with tempfile.TemporaryDirectory() as directory, fixture["serving"](
                Path(directory)/"reader.sock", self, withdraw):
            home = Path(directory)
            self.selection_file = home/"selection"
            select()
            configure()
            with resource(home, self) as path:
                status, _, metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")
                assert status == 200
                def advertised(expected):
                    status, headers, _ = send(path, oauth["init"])
                    assert status == 401
                    assert headers["WWW-Authenticate"].endswith(f'scope="{expected}"')
                    for suffix in ("", "/mcp"):
                        code, _, info = send(path, route="/.well-known/oauth-protected-resource"+suffix)
                        assert code == 200 and info["scopes_supported"] == expected.split()

                advertised(OFFLINE)
                assert metadata["scopes_supported"] == OFFLINE.split()
                first = issuer.exchange(metadata, server=issuer.server,
                                        credentials=dict(client_secret=issuer.secret))
                print("PASS OAuth challenge and metadata supply both requested scopes")
                prior = issuer.current
                listing = call("list_projects")
                assert fixture["result"](send(path, listing, first)[2]) == expected
                assert send(path, listing, prior)[0] == 401
                time.sleep(max(0, issuer.expires - time.time() + .05))
                assert send(path, oauth["listing"], first)[0] == 401
                assert send(path, listing, first)[0] == 401 and self.connections == 1
                issuer.refresh(prior, 401, client_id="another")
                issuer.refresh(prior, 401, client_secret="other")
                issuer.refresh(prior, 400, resource="https://other.example.org/mcp")
                issuer.refresh(prior, 400, scope="tasks:write")
                second = issuer.refresh(prior)
                assert first != second
                print("PASS access expired, invalid client, resource and escalation denied, refresh rotated")

            # Reconnect through the official proxy with a replacement access token.
            with resource(home, self) as path:
                oauth["through_proxy"](home, path, second, expected, OFFLINE)
                assert self.connections == 3
                current = issuer.current
                issuer.refresh(prior, 400)
                issuer.refresh(current, 400)
                print("PASS reconnect, two authenticated reads and simulated refresh family replay denial")
                for scope in (SCOPE, "offline_access " + SCOPE):
                    assert fixture["result"](send(path, listing, issuer.sign(scope=scope))[2]) == expected
                reads = self.connections
                for scope in ("offline_access", OFFLINE+" admin", SCOPE+" "+SCOPE, OFFLINE+" ", 1):
                    assert send(path, listing, issuer.sign(scope=scope))[0] == 403
                for changes in (dict(sub="other"), dict(client_id="other"), dict(exp=int(time.time())+950)):
                    assert send(path, listing, issuer.sign(scope=OFFLINE, **changes))[0] == 401
                for bad in (dict(selection=[]), dict(selection=self.scope*2), dict(selection=["*"]),
                            dict(anchor="all"), dict(selection=[self.child+"@1"]),
                            dict(selection=[self.child+"@00"]), dict(renewable=1),
                            dict(unknown=True), dict(expires_at=False)):
                    configure(grant | bad)
                    assert send(path, listing, second)[0] == 503
                configure(valid_from=int(time.time())+120)
                advertised(SCOPE)
                configure(dict(grant, renewable=False))
                advertised(SCOPE)
                assert send(path, listing, second)[0] == 403
                configure(None)
                assert send(path, listing, second)[0] == 403
                configure(dict(grant, expires_at=int(time.time())))
                advertised(SCOPE)
                assert send(path, listing, issuer.sign())[0] == 401
                configure(revoked=["example"])
                assert send(path, listing, issuer.sign())[0] == 401
                (home/"policy").unlink()
                assert send(path, listing, issuer.sign())[0] == 503
                assert self.connections == reads
                print("PASS local expiry, withdrawal, token, scope and malformed grant checks")

                def unavailable(token=second):
                    for name in ("list_projects", "health"):
                        status, _, response = send(path, call(name), token)
                        assert status == 200 and response["result"]["isError"]
                        assert "structuredContent" not in response["result"]
                        assert self.child not in json.dumps(response) and "Reading" not in json.dumps(response)

                configure(None)
                unavailable(issuer.sign())
                configure()
                self.reader_mode = "--discovery-read"
                unavailable()
                self.reader_mode = "--discovery-selected"
                for fault in (dict(expires_at=1), dict(expires_at=grant["expires_at"]+1),
                              dict(anchor=self.other), dict(selection=self.scope*2), dict(extra=0)):
                    select(**fault)
                    unavailable()
                select()
                self.selection_file.chmod(0o644)
                unavailable()
                self.selection_file.unlink()
                unavailable()
                select()
                for changes in (dict(anchor=self.other), dict(selection=[self.project+"@0"]),
                                dict(selection=[self.child+"@2"])):
                    configure(grant | changes)
                    unavailable()
                configure()
                self.withdraw = True
                status, headers, _ = send(path, listing, second)
                assert status == 401 and "offline_access" not in headers["WWW-Authenticate"]
                self.withdraw = False
                configure()
                assert before == fingerprint()
                print("PASS reader mismatch, generation pin, in-flight withdrawal and unchanged catalog")

                new = self.chat(dict(kind="create", name="Workshop", key=f"{720:032x}"))["id"]
                assert fixture["result"](send(path, listing, second)[2]) == expected
                both = self.review(self.child, new)
                self.scope = both["selection"]
                select()
                unavailable()
                configure(dict(grant, selection=self.scope[::-1]))
                unavailable()
                configure(dict(grant, selection=self.scope))
                assert fixture["result"](send(path, listing, second)[2])["projects"] == both["projects"]
                delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
                self.chat(delete)
                self.review(self.child, ok=False)
                unavailable()
                self.chat(dict(delete, kind="restore_project", expected=1))
                unavailable()
                self.scope = self.review(self.child)["selection"]
                assert self.scope == [self.child+"@2"]
                select()
                unavailable()
                configure(dict(grant, selection=self.scope))
                assert fixture["result"](send(path, listing, second)[2]) == expected
                print("PASS new project excluded, ordered selection, no partial list and explicit restore review")

                # Workspace discovery is an independent, dual opt-in. A
                # restored project requires explicit review even in this mode.
                dynamic = dict(grant, selection="active_and_new")
                configure(dynamic)
                unavailable()
                select(selection="active_and_new")
                def members():
                    value = fixture["result"](send(path, listing, second)[2])
                    assert list(value) == ["projects"]
                    rows = value["projects"]
                    assert all(set(row) == {"id", "name"} for row in rows)
                    return {row["id"] for row in rows}
                assert members() == {self.project, new}
                configure()
                unavailable()
                configure(dynamic)
                for change in (dict(expires_at=1), dict(expires_at=dynamic["expires_at"]-1),
                               dict(anchor=self.other), dict(selection="all")):
                    select(**(dict(selection="active_and_new") | change))
                    unavailable()
                select(selection="active_and_new")
                configure(dict(dynamic, selection="all"))
                assert send(path, listing, second)[0] == 503
                configure(dynamic)
                bad = call("list_projects", project=self.other)
                assert "error" in send(path, bad, second)[2]
                self.chat(dict(kind="delete_project", project=self.project,
                               name=self.review(self.project)["projects"][0]["name"], expected=0))
                assert members() == {new}
                for i in range(9):
                    child = self.chat(dict(kind="create", name=f"Fresh {i}", key=f"{740+i:032x}"))["id"]
                    if i == 0:
                        assert members() == {new, child}
                assert len(members()) == 10
                self.chat(dict(kind="delete_project", project=new, name="Workshop", expected=0))
                after = members()
                assert new not in after and len(after) == 9
                self.chat(dict(kind="restore_project", project=new, name="Workshop", expected=1))
                assert members() == after
                self.withdraw = True
                assert send(path, listing, second)[0] == 401
                self.withdraw = False
                configure(dynamic)
                assert members() == after
                print("PASS workspace opt-in, new members beyond eight, hidden anchor, Trash, restore and withdrawal")


if __name__ == "__main__":
    assert os.getuid() and sys.flags.isolated and __debug__
    os.umask(0o077)
    Selection().debug()
