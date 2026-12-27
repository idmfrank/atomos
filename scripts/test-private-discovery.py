"""Read-only MCP against a disposable workspace and optional local tunnel proxy."""
import contextlib
import hashlib
import http.client
import json
import os
from pathlib import Path
import runpy
import select
import socket
import subprocess as sp
import sys
import tempfile
import threading
import time

Work = runpy.run_path(str(Path(__file__).with_name("test-workspace-work.py")))["Work"]
UID = os.getuid()
INIT = dict(protocolVersion="2025-11-25", capabilities={}, clientInfo=dict(name="fixture", version="1"))


def rpc(method, params=None, number=1):
    msg = dict(jsonrpc="2.0", method=method)
    if params is not None:
        msg["params"] = params
    if number is not None:
        msg["id"] = number
    return json.dumps(msg).encode() + b"\n"


def call(tool, **args):
    return rpc("tools/call", dict(name=tool, arguments=args))


def check_tools(data):
    tools = data["result"]["tools"]
    assert [t["name"] for t in tools] == ["health", "list_projects"]
    assert all(t["annotations"]["readOnlyHint"] and t["inputSchema"]["additionalProperties"] is False for t in tools)


def result(data):
    r = data["result"]
    assert not r["isError"] and json.loads(r["content"][0]["text"]) == r["structuredContent"]
    return r["structuredContent"]


@contextlib.contextmanager
def serving(path, case, before_read=None):
    done = threading.Event()
    errors = []
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(str(path))
        listener.listen(2)
        listener.settimeout(0.1)

        def serve():
            try:
                while not done.is_set():
                    try:
                        peer, _ = listener.accept()
                    except TimeoutError:
                        continue
                    with peer:
                        case.connections += 1
                        if before_read:
                            before_read()
                        mode = getattr(case, "reader_mode", "--discovery-read")
                        args = ([case.selection_file, str(case.peer)] if mode == "--discovery-selected"
                                else [case.project, str(case.peer), *case.scope])
                        sp.run([case.projects_binary(), mode, *args], cwd=case.root, stdin=peer,
                               stdout=peer, stderr=sp.DEVNULL, env={}, timeout=9)
            except Exception as exc:
                errors.append(exc)

        thread = threading.Thread(target=serve)
        thread.start()
        try:
            yield
        finally:
            done.set()
            thread.join(11)
            assert not thread.is_alive() and not errors, errors


def proxy(client, cmd, home, expected):
    # A local control plane only. No credentials, real profile, or TCP ingress.
    info = home / "ready"
    ingress = home / "mcp.sock"
    assert not any(any(c.isspace() or c=="," for c in str(a)) for a in cmd)
    with sp.Popen([client, "dev", "proxy", "--duration", "35s",
                   "--listen-unix-socket", ingress, "--mcp-command", " ".join(map(str, cmd)),
                   "--url-file", info], cwd=home, stdin=sp.DEVNULL, stdout=sp.DEVNULL,
                  stderr=sp.DEVNULL, env={"HOME": str(home), "PATH": "/usr/bin:/bin",
                                        "MCP_STDIO_SEND_INITIALIZED_NOTIFICATION": "true"}) as proc:
        try:
            for _ in range(160):
                if info.is_file() and info.stat().st_size or proc.poll() is not None:
                    break
                time.sleep(.1)
            config = json.loads(info.read_bytes())
            assert config["mcp_unix_socket"] == str(ingress)
            assert config["control_plane_transport"] == "unix"
            headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}

            def send(msg):
                with contextlib.closing(http.client.HTTPConnection("localhost", timeout=8)) as con:
                    con.sock = socket.socket(socket.AF_UNIX)
                    con.sock.settimeout(8)
                    con.sock.connect(str(ingress))
                    con.request("POST", config["mcp_url_path"], msg, headers)
                    response = con.getresponse()
                    if response.getheader("Mcp-Session-Id"):
                        headers["Mcp-Session-Id"] = response.getheader("Mcp-Session-Id")
                    body = response.read(16384)
                    assert response.status in (200, 202, 204), response.status
                    if body.startswith((b"event:", b"data:")):
                        body = next(line[5:] for line in body.splitlines() if line.startswith(b"data:"))
                    return json.loads(body) if body.strip() else None

            hello = send(rpc("initialize", INIT))
            headers["MCP-Protocol-Version"] = hello["result"]["protocolVersion"]
            send(rpc("notifications/initialized", {}, None))
            check_tools(send(rpc("tools/list")))
            assert result(send(call("health")))["ready"] is True
            assert result(send(call("list_projects"))) == expected
            assert "error" in send(call("submit_task"))
            print("PASS official local proxy discovery, scoped result and write denial")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=7)
            except sp.TimeoutExpired:
                proc.kill()


class Probe(Work):
    def runTest(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            path = home / "scope.sock"
            binary = Path(os.environ["ATOMOS_DISCOVERY_BIN"]).resolve(strict=True)
            cmd = [binary, path, str(UID)]
            self.peer = UID
            self.scope = [self.child + "@0"]
            self.connections = 0
            expected = {"projects": [{"id": self.child, "name": "Reading"}]}

            def fingerprint():
                return [hashlib.sha256((self.root / f).read_bytes()).digest()
                        for f in ("projects.db", "history.guard")]

            def once(data, peer=UID, ok=True):
                r = sp.run([binary, path, str(peer)], input=data, capture_output=True,
                           env={}, cwd=home, timeout=10)
                assert (r.returncode == 0) == ok
                assert b"private-sentinel" not in r.stderr and self.child.encode() not in r.stderr
                return [json.loads(line) for line in r.stdout.splitlines()]

            start = rpc("initialize", INIT) + rpc("notifications/initialized", {}, None)
            listing = start + call("list_projects")
            before = fingerprint()
            with serving(path, self):
                invalid = [b"invalid\n", rpc("tools/list"), call("health"), rpc("initialize", INIT),
                           call("health"), rpc("notifications/initialized", {}, None),
                           rpc("tools/list", {"cursor": "private-sentinel"}),
                           call("create_project"), call("submit_task"), call("get_task_result"),
                           call("cancel_task"), call("get_task_status"), call("sudo"),
                           call("list_projects", project=self.other), call("health", command="private-sentinel"),
                           rpc("tools/call", {"name": "health", "as": "owner"}), rpc("initialize", INIT)]
                replies = once(b"".join(invalid))
                assert len(replies) == len(invalid)-1
                assert all("error" in r for i, r in enumerate(replies) if i != 3)
                assert self.connections == 0
                assert once(b'{"jsonrpc":"2.0","method":"ping","id":null}\n')[0]["error"]["code"] == -32600
                assert not once(b"x"*16385+b"\n", ok=False)
                assert not once(rpc("initialize", INIT)[:-1], ok=False)
                assert once(start + rpc("ping"))[-1]["result"] == {}
                for version in ("2025-03-26", "2025-06-18", "2025-11-25", "unknown"):
                    got = once(rpc("initialize", dict(INIT, protocolVersion=version)))
                    assert got[0]["result"]["protocolVersion"] == (version if version != "unknown" else INIT["protocolVersion"])
                assert once(listing, UID+1)[-1]["result"]["isError"]
                self.peer = UID+1
                assert once(listing)[-1]["result"]["isError"]
                self.peer = UID
                for invalid_scope in ([], ["invalid@0"], [self.other+"@0"], self.scope*2,
                                      [*self.scope, self.other+"@0"], [self.child+"@2"]):
                    self.scope = invalid_scope
                    assert once(listing)[-1]["result"]["isError"]
                self.scope = [self.child+"@0"]
                first, tools, health, projects = once(start+rpc("tools/list")+call("health")+call("list_projects"))
                assert first["result"]["capabilities"] == {"tools": {"listChanged": False}}
                check_tools(tools)
                assert result(health)["contract"] == "atomos.discovery.v1"
                assert result(projects) == expected
                assert result(once(listing)[-1]) == expected
                if client := os.environ.get("ATOMOS_TUNNEL_CLIENT"):
                    proxy(client, cmd, home, expected)
                self.scope = [self.project+"@0",self.child+"@0"]
                both = result(once(listing)[-1])["projects"]
                assert [p["id"] for p in both] == [self.project, self.child]
                assert all(set(p) == {"id", "name"} for p in both)
                self.scope = [self.child+"@0"]
                assert before == fingerprint()
                # Revoke while the same client remains connected.
                with sp.Popen(cmd, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL,
                              cwd=home, env={}) as proc:
                    def read():
                        assert select.select([proc.stdout], [], [], 8)[0]
                        return json.loads(proc.stdout.readline())
                    def send(data):
                        proc.stdin.write(data)
                        proc.stdin.flush()
                        return read()
                    try:
                        send(rpc("initialize", INIT))
                        assert result(send(rpc("notifications/initialized", {}, None)+call("list_projects"))) == expected
                        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
                        self.chat(delete)
                        assert send(call("list_projects"))["result"]["isError"]
                        self.chat(dict(delete, kind="restore_project", expected=1))
                        assert send(call("list_projects"))["result"]["isError"]
                        self.scope = [self.child+"@2"]
                        assert result(send(call("list_projects"))) == expected
                    finally:
                        proc.terminate()
                # A legitimate name or ID does not authorize a different checkout.
                self.sql("UPDATE project SET binding='changed' WHERE id='%s'" % self.child)
                assert once(listing)[-1]["result"]["isError"]
            assert once(listing)[-1]["result"]["isError"]


if __name__ == "__main__":
    assert sys.flags.isolated and __debug__ and os.getuid()
    os.umask(0o077)
    Probe().debug()
    print("PASS disposable discovery, permissions, scope changes, reconnect and unchanged storage")
