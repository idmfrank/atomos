"""Disposable credentials, local catalog and worker. No account or external connection."""
import hashlib
import os
from pathlib import Path
import runpy
import sqlite3
import sys

api = runpy.run_path(str(Path(__file__).with_name("test-mcp-planning.py")))
call, send, result, oauth = (api[k] for k in ("call", "send", "result", "oauth"))
OLD = api["ALL"]
ALL = OLD.replace("offline_access", "projects:results projects:cancel offline_access")


class Controls(api["intake"]["Intake"]):
    def exercise(self, home, path):
        self.configure(planning=True, task_controls=True)
        self.issuer.expected_scope = ALL
        metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        self.issuer.exchange(metadata, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        token = self.issuer.refresh(self.issuer.current)
        old = self.issuer.sign(scope=OLD)
        reader = self.issuer.sign(scope="projects:read projects:results")

        def ok(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and "Private details" not in str(data), (code, data)
            return result(data)

        def reject(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and ("error" in data or data["result"]["isError"]), (code, data)
            assert "structuredContent" not in str(data)

        def proxy(request, tools):
            assert len(tools) == 11
            assert [t["name"] for t in tools[-3:]] == ["get_task_status", "get_task_result", "cancel_task"]
            assert [t["annotations"]["readOnlyHint"] for t in tools[-3:]] == [True, True, False]
            assert tools[-1]["annotations"]["destructiveHint"]
            assert len(result(request(call("health"), old)[1])["capabilities"]) == 8
            assert len(result(request(call("health"), reader)[1])["capabilities"]) == 5
            assert len(result(request(call("health"))[1])["capabilities"]) == 11
        oauth["through_proxy"](home, path, token, ok(call("list_projects")), ALL, intake=proxy)
        for bad in (OLD+" projects:cancel", "projects:read projects:results projects:cancel"):
            assert send(path, call("health"), self.issuer.sign(scope=bad))[0] == 403

        name = "Check project"
        pid = ok(call("create_project", project_name=name, request_id="1"*32))["project_id"]
        dest = dict(project_id=pid, project_name=name)
        project = call("get_project_status", project_id=pid)

        def request(title, idx):
            receipt = ok(call("submit_task", **dest, title=title, details="Private details", request_id=idx*32))
            return dict(project_id=pid, plan=receipt["position"], number=1)

        def queue(task, key):
            args = dict(dest, position=task["plan"])
            q = ok(call("start_planning", **args, request_id=key*31+"1"))
            plan = ok(call("answer_clarification", **args, answer="overview", review=q["review"], request_id=key*31+"2"))
            approve = call("approve_work", **args, review=plan["review"], request_id=key*31+"3")
            assert ok(approve)["work_state"] == "queued"
            return approve

        def cancel(task, idx):
            view = ok(call("get_task_status", **task))
            assert view["cancellable"]
            return dict(**task, project_name=name, review=view["review"], request_id=idx*32)

        first = request("Verify the overview", "2")
        status = call("get_task_status", **first)
        read = call("get_task_result", **first)
        before = self.writes
        reject(status, old)
        reject(read, old)
        assert self.writes == before
        assert ok(read, reader)["evidence"] is None and ok(read)["result"] == "no_result"
        for changes in (dict(number=True), dict(number=2), dict(plan=0), dict(project_id="a"*32), dict(path="/")):
            reject(call("get_task_status", **(first | changes)))
        print("PASS renewed issuer, eleven tools, old permissions, result-only scope and exact selectors")
        stale = cancel(first, "3")
        queue(first, "4")
        reject(call("cancel_task", **stale))
        queued = cancel(first, "5")
        self.commit_drain()
        reject(call("cancel_task", **queued))
        proof = ok(read, reader)["evidence"]
        assert proof["kind"] == "overview" and proof["matched"] and proof["finished_s"] > 0
        overview = self.root / pid / "README.md"
        assert proof["sha256"] == hashlib.sha256(overview.read_bytes()).hexdigest()
        assert ok(read)["result"] == "checked" and not ok(status)["cancellable"]
        print("PASS checked worker result and exact overview digest, stale and terminal cancellation refused")
        second = request("Sample cancellation", "6")
        args = cancel(second, "7")
        stop = call("cancel_task", **args)
        before = self.writes
        reject(stop, reader)
        reject(stop, old)
        reject(stop, self.issuer.sign(scope=ALL.replace(" projects:cancel", "")))
        assert self.writes == before
        for change in (dict(project_name="Other"), dict(request_id="6"*32), dict(request_id="4"*31+"1"),
                       dict(review="0"*64), dict(plan=first["plan"])):
            reject(call("cancel_task", **(args | change)))
        saved = ok(stop)
        assert saved["state"] == "cancelled" and ok(stop) == saved
        reject(call("cancel_task", **dict(args, request_id="8"*32)))
        reject(call("submit_task", **dest, title="New", request_id="7"*32))
        reject(call("start_planning", **dest, position=second["plan"], request_id="8"*32))
        assert "requests" not in ok(project)
        assert ok(project)["status"] == "completed_with_cancellations"
        assert ok(project)["progress"]["by_state"] == dict(checked=1, cancelled=1)
        assert ok(call("get_task_result", **second))["evidence"]["stage"] == "request"
        print("PASS unplanned cancellation, exact replay, no reactivation, one checked task unchanged")
        third = request("Check project overview", "8")
        approval = queue(third, "9")
        stop_queue = call("cancel_task", **cancel(third, "a"))
        assert ok(stop_queue)["state"] == "cancelled"
        assert ok(approval)["work_state"] == "cancelled"
        fourth = request("Check overview contents", "b")
        queue(fourth, "c")
        overview.write_bytes(overview.read_bytes()+b"changed")
        self.commit_drain()
        failed = ok(call("get_task_result", **fourth))
        assert failed["state"] == "failed" and failed["evidence"]["matched"] is False
        assert "sha256" not in failed["evidence"]
        assert ok(call("get_task_result", **third))["evidence"]["stage"] == "queue"
        assert ok(stop) == saved and ok(read)["evidence"] == proof
        with sqlite3.connect(self.root / "projects.db") as db:
            assert db.execute("SELECT count(*) FROM mcp_cancellation").fetchone() == (2,)
            assert db.execute("PRAGMA foreign_key_check").fetchall() == []
        print("PASS queued cancellation survives worker restart, failed and historical results kept distinct")
        # Native preview and verification rows must release typed facts only.
        with sqlite3.connect(self.root / "projects.db") as db:
            db.executescript("""
                CREATE TABLE IF NOT EXISTS commit_job(task,project,change_key,state,created,prompt,answer,oid);
                CREATE TABLE IF NOT EXISTS preview_check(project,source,ordinal,task,branch,oid,passed);
                CREATE TABLE IF NOT EXISTS local_step(project,source,ordinal,state,evidence);
                CREATE TABLE IF NOT EXISTS local_result(task,project,source,base,tree,guide);
                CREATE TABLE IF NOT EXISTS local_verification(task,proof,finding,note);
            """)
            for pos in (1001,1002):
                db.execute("INSERT INTO planned_task VALUES(?,?,1,'Private details','Sample','Private details','[]','planned')",
                           (pid,pos))
            db.execute("INSERT INTO preview_check VALUES(?,1001,1,?,?,?,3)",(pid,"hidden","Private details","a"*40))
            db.execute("INSERT INTO local_step VALUES(?,1002,1,'unsupported','Private details')",(pid,))
            db.execute("INSERT INTO local_result VALUES('native',?,1002,?,NULL,'Private details')",(pid,"b"*40))
            db.execute("INSERT INTO commit_job VALUES('native',?,'records:1002','verified',1,NULL,NULL,NULL)",(pid,))
            db.execute("INSERT INTO local_verification VALUES('native',?,1,'Private details')",("c"*64,))
        def native(pos):
            return ok(call("get_task_result", project_id=pid, plan=pos, number=1))
        assert native(1001)["evidence"] == dict(kind="preview", commit="a"*40, checks_passed=3)
        assert native(1002)["evidence"] == dict(kind="local_step", commit="b"*40, plan_sha256="c"*64)
        assert native(1002)["result"] == "not_supported"
        with sqlite3.connect(self.root / "projects.db") as db:
            db.execute("DELETE FROM planned_task WHERE project=? AND source>1000",(pid,))
            db.execute("DELETE FROM local_verification WHERE task='native'")
            db.execute("DELETE FROM commit_job WHERE task='native'")
            for table in ("preview_check", "local_result", "local_step"):
                db.execute(f"DELETE FROM {table} WHERE project=? AND source>1000",(pid,))
        print("PASS native evidence projection excludes private fields")
        self.configure(planning=True)
        reject(status, old)
        assert send(path, read, token)[0] == 403
        self.configure(planning=True, task_controls=True)
        for kind, revision in [("delete_project", 0), ("restore_project", 1)]:
            self.chat(dict(kind=kind, project=pid, name=name, expected=revision))
            for msg in (status, read, stop):
                reject(msg)
        print("PASS policy removal, Trash and restore exclusions")


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__
    os.umask(0o077)
    Controls().debug()
