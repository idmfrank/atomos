"""Disposable OAuth and isolated Codex with simulated SDK transport. Never uses an owner's project."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "executor"))
from test_browser_utility import Planning, drain_program

suite = runpy.run_path(str(HERE / "test-mcp-tasks.py"))
call, send, result = (suite[k] for k in ("call", "send", "result"))
ALL = suite["ALL"].replace("offline_access", "projects:delegate offline_access")


def check_handoff(home):
    # No notification listener, wrong peer, and a valid socket that never replies.
    check = runpy.run_path(str(HERE / "executor/mcp_resource.py"))["check_delegation"]
    args = dict(project_id="a"*32, plan=5, number=1, request_id="b"*32)
    expected = dict(args, state="reserved")
    path = home/"request.sock"

    def notify(uid, cleanup):
        result = dict(expected, wake="c"*64)
        check(path, uid, args, "authorize_inference", result, cleanup)
        assert result == expected

    with ExitStack() as cleanup:
        notify(os.getuid(), cleanup)
    address = home/"atomos-delegate.sock"
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(address))
        server.listen()
        server.settimeout(2)
        for uid, frame in ((os.getuid()+1, b""), (os.getuid(), b"a"*32+b"c"*64)):
            with ExitStack() as cleanup:
                notify(uid, cleanup)
                conn, _ = server.accept()
                with conn:
                    conn.settimeout(2)
                    if frame:
                        assert conn.recv(97) == frame and conn.recv(1) == b""
                        # Admission has returned. The client still listens until
                        # the cold service ends its side of the exchange.
                        conn.sendall(b"1")
                    else:
                        cleanup.close()
                        assert conn.recv(1) == b""
    address.unlink()
    print("PASS saved receipt survives unavailable, mismatched and silent worker sockets")


class Delegate(suite["Controls"]):
    saved = True

    def exercise(self, home, path):
        check_handoff(home)
        self.commit_control("enable")
        title = "Build a command-line JSON tool. Return a list of the sums of consecutive pairs of integers. Leave a final unpaired integer unchanged."
        checks = "Examples [[[2,3,7],[5,7]],[[-1,2,3,4],[1,7]],[[],[]]]"
        confirmation = "APPROVE INCLUDED ONLY " + os.urandom(16).hex()
        digest = suite["hashlib"].sha256(f"{confirmation}\n{title}\n{checks}".encode()).hexdigest()
        pid = self.child
        self.configure(planning=True, task_controls=True, delegation=dict(project=pid, approval_sha256=digest, max_calls=1, max_units=1050000))
        self.issuer.expected_scope = ALL
        metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        self.issuer.exchange(metadata, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        token = self.issuer.refresh(self.issuer.current)
        old = self.issuer.sign(scope=suite["ALL"])

        def ok(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and not data.get("result", {}).get("isError"), (code, data)
            return result(data)

        def reject(msg, auth=token):
            code, _, data = send(path, msg, auth)
            assert code == 200 and ("error" in data or data["result"]["isError"]), (code, data)
            assert "structuredContent" not in str(data)

        assert len(ok(call("health"), old)["capabilities"]) == 11
        assert len(ok(call("health"))["capabilities"]) == 13
        assert send(path, call("health"), self.issuer.sign(scope="projects:read projects:delegate"))[0] == 403
        dest = dict(project_id=pid, project_name="Reading")
        project = call("get_project_status", project_id=pid)

        def save(title, answer, key):
            request = ok(call("submit_task", **dest, title=title, request_id=key*31+"1"))
            args = dict(dest, position=request["position"])
            q = ok(call("start_planning", **args, request_id=key*31+"2"))
            review = ok(call("answer_clarification", **args, answer=answer, review=q["review"], request_id=key*31+"3"))
            ok(call("approve_work", **args, review=review["review"], request_id=key*31+"4"))
            return dict(dest, plan=request["position"], number=1)

        local = save("Verify the project overview", "overview", "1")
        self.commit_drain()
        assert ok(call("review_delegation", **local))["max_calls"] == 0
        pending = ok(call("submit_task", **dest, title="Cancel this sample", request_id="2"*32))
        other = dict(project_id=pid, plan=pending["position"], number=1)
        proof = ok(call("get_task_status", **other))
        ok(call("cancel_task", **other, project_name="Reading", request_id="3"*32, review=proof["review"]))
        reject(call("review_delegation", **other, project_name="Reading"))
        print("PASS local work spent zero, cancelled sample preserved, renewed grant and 13 capabilities")

        selected = save(title, checks, "4")
        preview = call("review_delegation", **selected)
        before = self.writes
        reject(preview, old)
        assert self.writes == before
        for wrong in (dict(number=2), dict(project_name="Other"), dict(project_id=self.project), dict(prompt="override")):
            reject(call("review_delegation", **(selected | wrong)))
        view = ok(preview)
        prompt = view["body"]["input"][0]["content"]
        assert json.loads(prompt.splitlines()[-1]) == {"request": title} and "Examples " not in prompt
        grant = dict(selected, request_id="5"*32, review=view["review"], expires_at=view["expires_at"],
                     confirmation=confirmation, max_calls=1, max_units=1050000)
        delegate = call("delegate_task", **grant)
        reject(delegate, old)
        for bad in (dict(max_calls=2), dict(max_units=1), dict(review="0"*64), dict(expires_at=1),
                    dict(request_id="4"*31+"2"), dict(confirmation="yes"), dict(confirmation="APPROVE INCLUDED ONLY "+"0"*32), dict(prompt="other"), dict(plan=local["plan"])):
            reject(call("delegate_task", **(grant | bad)))
        print("PASS exact disclosure, private checks omitted, stale reviews, changed limits and reused IDs denied")
        answer = dict(summary="Sum pairs", main="def solve(value): return [sum(value[i:i+2]) for i in range(0,len(value),2)]",
                      helper="", examples=[[[1], [1]], [[2,4], [6]], [[2,2,0], [4,0]]])
        task = self.page()["progress"]["utility_task"]
        proc, peer = Planning.exercise(self, task, prompt, answer, None, utility=True, delegation=home)
        receipt = ok(delegate)
        assert receipt["state"] == "reserved" and "wake" not in receipt and ok(delegate) == receipt
        reject(call("delegate_task", **(grant | dict(request_id="6"*32))))
        reject(preview)
        assert proc.wait(timeout=180) == 0 and peer.wait(timeout=10) == 0
        self.start()
        self.login()
        drain_program(self)
        status = ok(project)
        assert status["progress"]["by_state"] == {"checked": 1, "cancelled": 1, "examples_passed": 1}, status
        evidence = ok(call("get_task_result", project_id=pid, plan=selected["plan"], number=1))
        assert evidence["result"] == "examples_only", evidence
        fact = evidence["evidence"]
        assert fact["passed"] == fact["total"] == 6 and fact["pinned"] == 3 and fact["units"] > 0
        assert self.git("rev-parse", "atomos-"+task).strip() == fact["commit"]
        assert ok(delegate) == receipt
        frame = dict(kind="take_delegation", project=pid, task=task,
                     policy=suite["hashlib"].sha256((home/"policy").read_bytes()).hexdigest())
        assert subprocess.run([self.projects_binary(), "--utility-control", self.project], cwd=self.root, env={},
                              input=json.dumps(frame), text=True, capture_output=True).returncode != 0
        print("PASS one simulated turn, single consumption, six checks, usage evidence and private Git branch")



        # Exercise migration from the original single-row schema.
        import sqlite3
        with sqlite3.connect(self.root/"projects.db") as db:
            sql = db.execute("SELECT sql FROM sqlite_schema WHERE name='mcp_delegation'").fetchone()[0]
            db.execute("ALTER TABLE mcp_delegation RENAME TO old_receipt")
            db.execute(sql.replace("PRIMARY KEY(project,source)", "PRIMARY KEY(project)"))
            db.execute("INSERT INTO mcp_delegation SELECT * FROM old_receipt")
            db.execute("DROP TABLE old_receipt")
        self.configure(planning=True, task_controls=True, delegation=dict(
            project=pid, max_calls=1, max_units=1050000, lifetime_calls=2))
        budget = call("get_inference_budget", **dest)
        assert len(ok(call("health"))["capabilities"]) == 12
        reject(budget)
        reject(delegate)
        self.issuer.expected_scope = ALL.replace("offline_access", "projects:budget offline_access")
        metadata = send(path, route="/.well-known/oauth-protected-resource/mcp")[2]
        self.issuer.exchange(metadata, server=self.issuer.server, credentials=dict(client_secret=self.issuer.secret))
        mobile = self.issuer.refresh(self.issuer.current)
        def read(msg):
            return ok(msg, mobile)
        assert len(read(call("health"))["capabilities"]) == 14
        assert send(path, call("health"), self.issuer.sign(scope="projects:read projects:budget"))[0] == 403
        reject(call("get_inference_budget", **(dest | dict(project_id=self.project))), mobile)
        assert read(call("review_delegation", **local))["max_calls"] == 0
        balance = read(budget)
        assert balance == dict(project_id=pid, lifetime_calls=2, reserved_calls=1, remaining_calls=1, units_per_call=1050000)
        print("PASS mobile grant, previous slot counted, old scope and wrong project denied")
        title = "Build a command-line JSON tool. Return the running totals of a list of integers."
        sample = save(title, "Examples [[[4,-6,3],[4,-2,1]],[[],[]],[[0],[0]]]", "7")
        review = read(call("review_delegation", **sample))
        prompt = review["body"]["input"][0]["content"]
        assert review["budget"] == balance and json.loads(prompt.splitlines()[-1]) == {"request": title}
        args = dict(sample, review=review["review"], expires_at=review["expires_at"], max_calls=1,
                    max_units=1050000, owner_confirmed=True, included_only=True, request_id="8"*32)
        authorize = call("authorize_inference", **args)
        reject(authorize)
        for bad in (dict(max_calls=2), dict(max_units=0), dict(review="e"*64), dict(expires_at=1),
                    dict(owner_confirmed=False), dict(included_only=1), dict(confirmation=confirmation),
                    dict(request_id="5"*32), dict(plan=selected["plan"]), dict(project_id=self.project)):
            reject(call("authorize_inference", **(args | bad)), mobile)
        assert read(budget) == balance
        print("PASS exact request only, legacy approval, changed limits and stale reviews denied")
        answer = dict(summary="Running totals", helper="",
                      main="def solve(value): return [sum(value[:i+1]) for i in range(len(value))]",
                      examples=[[[7], [7]], [[1,-4], [1,-3]], [[5,5,0],[5,10,10]]])
        (home/"atomos-delegate.sock").unlink(missing_ok=True)
        # Lose the notification before the worker has ever been started.
        initial = read(authorize)
        assert initial["state"] == "reserved" and "wake" not in initial
        full = balance | dict(reserved_calls=2, remaining_calls=0)
        assert read(budget) == full
        inspect = call("review_delegation", **sample)
        reject(inspect, mobile)
        def set_fixture(change):
            with sqlite3.connect(self.root/"projects.db") as db:
                assert db.execute("UPDATE mcp_delegation SET "+change+" WHERE source=? AND project=?",
                                  (sample["plan"],pid)).rowcount == 1
        set_fixture("deadline=unixepoch()-1")
        for change, undo in [("taken=unixepoch()", "taken=NULL"), ("units=0", "units=NULL"),
                             ("passed=0", "passed=NULL"), ("serial=serial+1", "serial=serial-1")]:
            set_fixture(change)
            reject(inspect, mobile)
            set_fixture(undo)
        assert read(authorize) == initial
        retry = read(inspect)
        assert retry["recovery"] == "unclaimed" and retry["body"] == review["body"]
        assert retry["budget"] == full and retry["review"] != args["review"]
        reject(call("authorize_inference", **(args | dict(request_id="d"*32))), mobile)
        restore = args | dict(request_id="e"*32,review=retry["review"],expires_at=retry["expires_at"])
        resume = call("authorize_inference", **restore)
        reject(resume)
        for bad in (dict(request_id=args["request_id"]), dict(max_units=1), dict(included_only=False),
                    dict(owner_confirmed=False), dict(expires_at=1),dict(plan=selected["plan"])):
            reject(call("authorize_inference", **(restore | bad)), mobile)
        print("PASS lost notification, unchanged ceiling, claimed, usage, stale and wrong consent refused")
        proc, peer = Planning.exercise(self, None, prompt, answer, None, utility=True, correction=True, delegation=home)
        reserved = read(resume)
        assert reserved["state"] == "reserved" and "wake" not in reserved and read(resume) == reserved
        reject(call("authorize_inference", **(args | dict(request_id="9"*32))), mobile)
        assert read(budget) == balance | dict(reserved_calls=2, remaining_calls=0)
        assert proc.wait(timeout=180) == 0 and peer.wait(timeout=10) == 0
        self.start()
        self.login()
        drain_program(self)
        assert read(project)["progress"]["by_state"] == {"checked":1, "cancelled":1, "examples_passed":2}
        assert read(call("get_task_result", project_id=pid, plan=selected["plan"], number=1)) == evidence
        assert self.git("rev-parse", "atomos-"+task).strip() == fact["commit"]
        other = read(call("get_task_result", project_id=pid, plan=sample["plan"], number=1))["evidence"]
        assert other["passed"] == other["total"] == 6 and other["pinned"] == 3 and other["units"] > 0
        assert other["commit"] != fact["commit"]
        assert read(authorize) == initial and read(resume) == reserved
        reject(inspect, mobile)
        with sqlite3.connect(self.root/"projects.db") as db:
            assert db.execute("SELECT count(*) FROM mcp_dispatch").fetchone()==(1,)
            assert db.execute("SELECT count(*) FROM mcp_delegation").fetchone()==(2,)
        print("PASS same slot recovered once, original receipt retained and replay silent")
        assert read(budget)["remaining_calls"] == 0
        third = save("Build a command-line JSON tool. Return all entries unchanged.", "Examples [[[1],[1]],[[],[]],[[0],[0]]]", "b")
        reject(call("review_delegation", **third), mobile)
        assert read(budget)["reserved_calls"] == 2
        reject(call("authorize_inference", **(args | third | dict(request_id="a"*32))), mobile)
        assert read(budget)["remaining_calls"] == 0
        print("PASS two distinct commits, earlier evidence preserved, six more checks, project ceiling enforced")


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__ and os.getuid()
    os.umask(0o077)
    Delegate().debug()
