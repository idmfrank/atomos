"""Disposable OAuth and isolated Codex with simulated SDK transport. Never uses an owner's project."""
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

    def notify(uid):
        result = dict(expected, wake="c"*64)
        check(path, uid, args, "delegate_task", result)
        assert result == expected

    notify(os.getuid())
    address = home/"atomos-delegate.sock"
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(address))
        server.listen()
        server.settimeout(2)
        for uid, frame in ((os.getuid()+1, b""), (os.getuid(), b"a"*32+b"c"*64)):
            notify(uid)
            conn, _ = server.accept()
            with conn:
                assert conn.recv(97) == frame and conn.recv(1) == b""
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


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__ and os.getuid()
    os.umask(0o077)
    Delegate().debug()
