"""Full intake path with a private proxy, disposable issuer and a real test catalog."""
import contextlib
import json
import os
from pathlib import Path
import runpy
import socket
import sqlite3
import subprocess as sp
import sys
import tempfile
import threading
import time

renewal = runpy.run_path(str(Path(__file__).with_name("test-renewable-discovery.py")))
oauth = renewal["oauth"]
fixture = oauth["fixture"]
call, send, result = oauth["call"], oauth["send"], fixture["result"]
SCOPES = "projects:read projects:write offline_access"


@contextlib.contextmanager
def writer(home, case):
    stopped = threading.Event()
    failures = []
    with socket.socket(socket.AF_UNIX) as sock:
        sock.bind(str(home / "writer.sock"))
        sock.listen(4)
        sock.settimeout(.1)

        def run():
            try:
                while not stopped.is_set():
                    try:
                        conn, _ = sock.accept()
                    except TimeoutError:
                        continue
                    with conn:
                        case.writes += 1
                        if case.withdraw:
                            case.configure(revoked=["example"])
                        p = sp.run([case.projects_binary(), "--mcp-intake", home / "policy", home / "selection", str(case.writer_uid)],
                                   cwd=case.root, stdin=conn, stdout=conn, stderr=sp.PIPE, env={}, timeout=10)
                        assert p.returncode in (0, 1) and (not p.stderr or p.stderr == b"project catalog request refused or incomplete\n")
            except Exception as exc:
                failures.append(exc)
        t = threading.Thread(target=run)
        t.start()
        try:
            yield
        finally:
            stopped.set()
            t.join(12)
            assert not t.is_alive() and not failures, failures


class Intake(fixture["Work"]):
    def runTest(self):
        self.peer = self.writer_uid = self.tunnel_uid = os.getuid()
        self.writes = self.connections = 0
        self.reader_mode = "--discovery-selected"
        self.withdraw = False
        self.issuer = renewal["Rotating"]()
        self.issuer.expected_scope = SCOPES
        serial = oauth["serialization"]
        public = self.issuer.key.public_key().public_bytes(
            serial.Encoding.PEM, serial.PublicFormat.SubjectPublicKeyInfo).decode()
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            self.writer = home / "writer.sock"
            self.selection_file = home / "selection"
            grant = dict(anchor=self.project, selection="active_with_progress", expires_at=int(time.time())+600)
            self.selection_file.write_text(json.dumps(grant))
            policy = dict(issuer=oauth["ISSUER"], resource=oauth["RESOURCE"], subject="owner",
                          client_id=self.issuer.client.client_id, kid="one", public_key=public, intake="Assistant",
                          revoked=[], grant=dict(grant, renewable=True), valid_from=int(time.time())-1)

            def configure(**changes):
                (home / "next").write_text(json.dumps(policy | changes))
                (home / "next").replace(home / "policy")
            self.configure = configure
            configure()
            with fixture["serving"](home / "reader.sock", self), writer(home, self), oauth["resource"](home, self) as path:
                self.exercise(home, path)

    def exercise(self, home, path):
        metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        first = self.issuer.exchange(metadata, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        assert result(send(path, call("health"), first)[2])["ready"]
        first_expiry = self.issuer.expires
        previous = self.issuer.current
        token = self.issuer.refresh(previous)
        print("PASS separate write scope advertised, code exchanged and access renewed offline")
        def read(body):
            code, _, data = send(path, body, token)
            assert code == 200, code
            return result(data)
        def refused(body):
            code, _, data = send(path, body, token)
            assert code == 200 and ("error" in data or data["result"]["isError"])
            assert "structuredContent" not in str(data) and "Private" not in str(data)

        listing = call("list_projects")
        initial = read(listing)
        create = dict(request_id="a"*32, project_name="Practice")
        project = call("create_project", **create)
        task = dict(request_id="b"*32, title="Check the printed layout", details="Private instructions")
        for scope in ("projects:read", "projects:read offline_access", "offline_access projects:read"):
            limited = self.issuer.sign(scope=scope)
            assert result(send(path, listing, limited)[2]) == initial
            assert "create_project" not in result(send(path, call("health"), limited)[2])["capabilities"]
            assert send(path, oauth["listing"], limited)[2] == send(path, oauth["listing"], token)[2]
            for body in (project, call("submit_task", project_id=self.child, project_name="Reading", **task)):
                code, _, data = send(path, body, limited)
                assert code == 200 and data["result"]["isError"] is True
                challenge, = data["result"]["_meta"]["mcp/www_authenticate"]
                assert 'error="insufficient_scope"' in challenge and 'error_description="' in challenge
                assert f'scope="{SCOPES}"' in challenge and 'resource_metadata="' in challenge
                assert "Private" not in str(data) and "structuredContent" not in data["result"]
                assert self.writes == 0
        print("PASS read-only discovery, renewable read tokens and per-tool consent without a writer connection")
        for scope in ("projects:write", SCOPES+" tasks:run", SCOPES+" projects:read", "projects:read  offline_access"):
            assert send(path, project, self.issuer.sign(scope=scope))[0] == 403
        assert send(path, project, self.issuer.sign(scope=SCOPES, sub="other"))[0] == 401
        assert send(path, project, self.issuer.sign(scope=SCOPES, client_id="wrong"))[0] == 401
        for changes in (dict(request_id="x"), dict(execute=True), dict(project_name=""), dict(project_name="x"*65)):
            refused(call("create_project", **(create | changes)))
        refused(call("delete_project", project_id=self.child))
        assert self.writes == 0
        self.configure(grant=None)
        assert send(path, project, token)[0] == 503
        self.configure()
        prior = self.selection_file.read_text()
        self.selection_file.write_text(json.dumps(json.loads(prior) | dict(selection="active_and_new")))
        refused(project)
        self.selection_file.write_text(prior)
        self.writer_uid += 1
        refused(project)
        self.writer_uid -= 1
        self.withdraw = True
        assert send(path, project, token)[0] == 401
        self.withdraw = False
        self.configure()
        assert read(listing) == initial
        print("PASS denied wrong user, client, scopes, commands, local peer and withdrawn policy")

        def exercise_proxy(request, tools):
            assert [t["name"] for t in tools] == ["health", "list_projects", "get_project_status",
                                                   "create_project", "submit_task"]
            for i, t in enumerate(tools):
                assert t["annotations"]["readOnlyHint"] == (i < 3)
                assert not t["inputSchema"]["additionalProperties"]
            # Simulate a client caching the scopes of the original read-only connection.
            status, catalog = request(oauth["listing"], limited)
            assert status == 200 and catalog["result"]["tools"] == tools
            status, blocked = request(project, limited)
            assert status == 200 and blocked["result"]["isError"]
            assert SCOPES in blocked["result"]["_meta"]["mcp/www_authenticate"][0]
            receipt = result(request(project)[1])
            pid = receipt["project_id"]
            assert receipt == dict(state="created", request_id=create["request_id"], project_id=pid)
            assert result(request(project)[1]) == receipt
            task.update(project_id=pid, project_name=create["project_name"])
            saved = result(request(call("submit_task", **task))[1])
            assert saved == dict(state="received", request_id=task["request_id"], project_id=pid, position=2)
            assert "Private" not in str(saved)
            assert result(request(call("submit_task", **task))[1]) == saved
            assert read(call("health"))["capabilities"] == [t["name"] for t in tools]
            after = read(listing)
            assert len(after["projects"]) == len(initial["projects"]) + 1
            assert all(p in after["projects"] for p in initial["projects"])
            initial.update(after)
        oauth["through_proxy"](home, path, token, initial, SCOPES, intake=exercise_proxy)
        pid = task["project_id"]
        assert dict(id=pid, name="Practice") in read(listing)["projects"]
        assert (self.root / pid / "checkout" / ".git").is_dir()
        print("PASS official local proxy, private Git creation and matching durable submission receipts")
        status = call("get_project_status", project_id=pid)
        assert result(send(path, status, limited)[2]) == read(status)
        assert send(path, call("submit_task", **task), limited)[2]["result"]["isError"]
        view = read(status)
        assert view["status"] == "needs_review" and view["progress"]["total"] == 0
        assert view["requests"] == [dict(title=task["title"], position=2)]
        assert view["activity_by_state"] == {"request": {"requested": 1}}
        assert "Private" not in str(view)
        queue = self.action("task_queue", project=pid, offset=0)["items"]
        assert len(queue) == 1 and queue[0]["label"] == task["title"] and queue[0]["created_s"] > 0
        page = self.chat(dict(kind="conversation", project=pid, action=dict(kind="page")))
        assert len([e for e in page["events"] if e.get("inbox_sender") == "Assistant"]) == 1
        assert "Private instructions" in str(page)
        for delta in [dict(title="Different"), dict(project_id=self.child, project_name="Reading"),
                      dict(request_id="c"*32), dict(request_id="a"*32), dict(run=True), dict(title="x\ny"),
                      dict(project_name="Wrong"), dict(project_id=self.other), dict(details="x"*3001)]:
            refused(call("submit_task", **(task | delta)))
        refused(call("create_project", request_id="b"*32, project_name="Another"))
        refused(call("create_project", request_id="c"*32, project_name="practice"))
        refused(call("create_project", request_id="a"*32, project_name="Elsewhere"))
        assert read(status) == view
        time.sleep(max(0, first_expiry-time.time()+.1))
        assert send(path, project, first)[0] == 401
        fresh = call("submit_task", **(task | dict(request_id="d"*32, project_id=self.child, project_name="Reading")))
        assert read(fresh)["state"] == "received"
        self.stop(self.proc)
        self.start()
        self.login()
        assert read(status) == view
        assert result(send(path, call("submit_task", **task),
                           self.issuer.sign(scope="projects:write projects:read", jti="next"))[2])["position"] == 2
        with sqlite3.connect(self.root / "projects.db") as db:
            assert db.execute("SELECT count(*) FROM mcp_submission").fetchone() == (2,)
            assert db.execute("SELECT count(*) FROM assignment").fetchone() == (0,)
        print("PASS existing project, HTTPS panel and sender, restart, duplicate and changed-intent rejection, no assignment")
        # Once the source has planned steps it must not also count as a new request.
        with sqlite3.connect(self.root / "projects.db") as db:
            db.execute("CREATE TABLE planned_task(project,source,ordinal,action,acceptance,dependencies,state)")
            db.execute("INSERT INTO planned_task VALUES(?,2,1,'Prepare layout','Private test','[]','planned')",(pid,))
        planned = read(status)
        assert "requests" not in planned and planned["progress"]["total"] == 1
        assert planned["tasks"][0]["title"] == "Prepare layout"
        assert read(call("submit_task", **task))["position"] == 2
        assert read(status) == planned
        print("PASS request replaces itself with planned steps without duplicate counting")
        for kind, revision in [("delete_project", 0), ("restore_project", 1)]:
            self.chat(dict(kind=kind, project=pid, name="Practice", expected=revision))
            refused(status)
            refused(project)
            refused(call("submit_task", **task))
            refused(call("submit_task", **(task | dict(request_id="e"*32, title="New"))))
        print("PASS Trash and restore exclude status, creation replay and task submission")


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__
    os.umask(0o077)
    Intake().debug()
