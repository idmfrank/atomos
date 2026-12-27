"""Local OAuth to project worker. No real issuers, projects or provider services."""
import json
import os
from pathlib import Path
import runpy
import sqlite3
import sys

intake = runpy.run_path(str(Path(__file__).with_name("test-mcp-intake.py")))
call, send, result = (intake[k] for k in ("call", "send", "result"))
oauth = intake["oauth"]
PLAN = "projects:read projects:write projects:plan"
ALL = PLAN + " projects:approve offline_access"


class Delegation(intake["Intake"]):
    def exercise(self, home, path):
        self.configure(planning=True)
        self.issuer.expected_scope = ALL
        metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        self.issuer.exchange(metadata, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        token = self.issuer.refresh(self.issuer.current)
        limited = self.issuer.sign(scope=intake["SCOPES"])
        planner = self.issuer.sign(scope=PLAN)

        def ok(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200, code
            return result(data)

        def reject(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and ("error" in data or data["result"]["isError"]), (code, data)
            assert "structuredContent" not in str(data)

        def scope(msg, auth, required):
            before = self.writes
            code, _, data = send(path, msg, auth)
            assert code == 200 and data["result"]["isError"]
            assert required in data["result"]["_meta"]["mcp/www_authenticate"][0]
            assert self.writes == before

        existing = ok(call("list_projects"))
        def proxy(request, tools):
            assert [t["name"] for t in tools[5:]] == ["start_planning", "answer_clarification", "approve_work"]
            assert all(not t["annotations"]["readOnlyHint"] for t in tools[5:])
            assert tools[-1]["annotations"]["destructiveHint"]
            assert len(result(request(call("health"), limited)[1])["capabilities"]) == 5
            assert len(result(request(call("health"), planner)[1])["capabilities"]) == 7
            assert len(result(request(call("health"))[1])["capabilities"]) == 8
        oauth["through_proxy"](home, path, token, existing, ALL, intake=proxy)
        for scope_string in (PLAN+" projects:plan", "projects:read projects:approve", ALL+" files:read"):
            assert send(path, call("health"), self.issuer.sign(scope=scope_string))[0] == 403
        print("PASS local proxy, renewable scopes, eight advertised tools, least privilege and denied scope gaps")
        name = "Reopen test"
        pid = ok(call("create_project", project_name=name, request_id="1"*32), limited)["project_id"]
        dest = dict(project_id=pid, project_name=name)
        status = call("get_project_status", project_id=pid)
        req = ok(call("submit_task", **dest, title="Verify the private overview after reopening.",
                      request_id="2"*32), limited)
        source = dict(dest, position=req["position"])
        start = call("start_planning", **source, request_id="3"*32)
        scope(start, limited, "projects:plan")
        for changes in [dict(position=True), dict(position=1), dict(position=3), dict(project_name="Wrong"),
                        dict(request_id="2"*32), dict(command="write"), dict(position="2")]:
            reject(call("start_planning", **(dict(source, request_id="3"*32) | changes)))
        q = ok(start, planner)
        assert q == ok(start) and q["state"] == "question" and "overview" in q["question"]
        assert ok(status)["progress"]["total"] == 0
        reject(call("approve_work", **source, request_id="4"*32, review=q["review"]))
        reply = dict(source, request_id="4"*32, answer="overview", review=q["review"])
        answer = call("answer_clarification", **reply)
        scope(answer, limited, "projects:plan")
        plan = ok(answer, planner)
        assert plan == ok(answer) and plan["state"] == "review" and plan["effect"] == "overview"
        assert plan["answers"] == ["overview"] and plan["review"] != q["review"]
        reject(call("answer_clarification", **dict(reply, answer="repository")))
        reject(call("answer_clarification", **dict(reply, request_id="5"*32)))
        reject(call("submit_task", **dest, request_id="4"*32, title="Another"))
        assert ok(status)["progress"]["total"] == 0
        approval = dict(source, request_id="5"*32, review=plan["review"])
        approve = call("approve_work", **approval)
        scope(approve, planner, "projects:approve")
        reject(call("approve_work", **dict(approval, review=q["review"])))
        reject(call("approve_work", **dict(approval, publish=True)))
        self.configure(planning=True, revoked=["different"])
        reject(approve)
        self.configure(planning=True)
        with sqlite3.connect(self.root / "projects.db") as db:
            db.execute("UPDATE mcp_decision SET issued=unixepoch()-601")
        reject(approve)
        assert "review" not in ok(answer)
        ok(call("submit_task", **dest, title="Add a counter", details="Private notes", request_id="6"*32))
        review = ok(call("start_planning", **source, request_id="7"*32))
        assert review["review"] != plan["review"]
        reject(approve)
        print("PASS pending question, durable answer, no early work, stale policy, expired review and history changes")
        approval.update(review=review["review"])
        approve = call("approve_work", **approval)
        receipt = ok(approve)
        assert receipt["work_state"] == "queued" and receipt == ok(approve)
        reject(call("approve_work", **dict(approval, request_id="8"*32)))
        assert ok(status)["tasks"][0]["state"] == "queued"
        self.commit_drain()
        assert ok(approve)["work_state"] == "checked"
        view = ok(status)
        assert view["tasks"][0]["state"] == "checked" and view["progress"]["total"] == 1
        assert len(view["requests"]) == 1
        page = self.chat(dict(kind="conversation", project=pid, action=dict(kind="page")))
        assert any(e.get("planning", {}).get("local_state") == "checked" and
                   e.get("inbox_sender") == "Assistant" for e in page["events"])
        print("PASS one approved assignment, worker restart, fresh overview read, checked task and sender in workspace")
        second = dict(dest, position=view["requests"][0]["position"])
        q2 = ok(call("start_planning", **second, request_id="9"*32))
        check = "The counter starts at zero."
        p2 = ok(call("answer_clarification", **second, request_id="a"*32, review=q2["review"], answer=check))
        assert p2["effect"] == "plan_only" and p2["tasks"][0]["check"] == check
        assert "Private notes" not in str(p2)
        saved = ok(call("approve_work", **second, request_id="b"*32, review=p2["review"]))
        assert saved["work_state"] == "planned"
        assert "requests" not in ok(status) and ok(status)["progress"]["total"] == 2
        with sqlite3.connect(self.root / "projects.db") as db:
            assert db.execute("SELECT count(*) FROM assignment WHERE project=?", (pid,)).fetchone() == (0,)
            assert db.execute("SELECT count(*) FROM mcp_approval").fetchone() == (2,)
        def queue_check(title, answer, prefix):
            task = ok(call("submit_task", **dest, title=title, request_id=prefix+"1"))
            args = dict(dest, position=task["position"])
            q3 = ok(call("start_planning", **args, request_id=prefix+"2"))
            review = ok(call("answer_clarification", **args, answer=answer,
                             review=q3["review"], request_id=prefix+"3"))
            receipt = call("approve_work", **args, review=review["review"], request_id=prefix+"4")
            assert ok(receipt)["work_state"] == "queued"
            return receipt
        changed = queue_check("Check this project overview", "overview", "d"*31)
        other = queue_check("Verify local repository", "repository", "e"*31)
        overview = self.root / pid / "README.md"
        original = overview.read_bytes()
        overview.write_bytes(original+b"Changed after approval.")
        self.commit_drain()
        assert ok(changed)["work_state"] == "failed"
        assert ok(other)["work_state"] == "checked"
        overview.write_bytes(original)
        assert ok(changed)["work_state"] == "failed"
        print("PASS changed overview fails closed, independent repository check and no automatic retry")
        # Exercise the existing multi-question proposal format without a provider.
        title = "Show records and sort them."
        source3 = dict(dest, position=ok(call("submit_task", **dest, title=title, request_id="c"*32))["position"])
        proposal = dict(objective="Catalog", assumptions=[], questions=["Which records?", "Sort by what?"],
                        tasks=[dict(source="Show records", action="List records", check="List opens", after=[]),
                               dict(source="and sort them.", action="Sort list", check="Order matches", after=[1])])
        with sqlite3.connect(self.root / "projects.db") as db:
            db.execute("INSERT INTO project_plan VALUES(?,?,?,?,?,1,1,NULL)",
                       (pid, source3["position"], "a"*64, "b"*64, json.dumps(proposal)))
        multi = ok(call("start_planning", **source3, request_id="f"*31+"1"))
        for i, decision in enumerate(("Books", "Title")):
            assert multi["question"] == proposal["questions"][i]
            reject(call("approve_work", **source3, request_id="f"*31+"4", review=multi["review"]))
            multi = ok(call("answer_clarification", **source3, request_id="f"*31+str(i+2),
                            review=multi["review"], answer=decision))
        assert multi["state"] == "review" and multi["tasks"][1]["after"] == [1]
        assert multi["answers"] == ["Books", "Title"]
        assert ok(call("approve_work", **source3, request_id="f"*31+"4",
                       review=multi["review"]))["work_state"] == "planned"
        assert ok(status)["progress"]["total"] == 6
        print("PASS two questions, dependent tasks, no premature approval and correct counts")
        self.configure()
        assert len(ok(call("health"), limited)["capabilities"]) == 5
        reject(start, limited)
        self.configure(planning=True)
        for kind, revision in [("delete_project", 0), ("restore_project", 1)]:
            self.chat(dict(kind=kind, project=pid, name=name, expected=revision))
            for msg in (start, answer, approve):
                reject(msg)
        print("PASS general backlog only, details excluded, policy removal, Trash and restored project refusal")


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__
    os.umask(0o077)
    Delegation().debug()
