"""Run from a trusted checkout with -I -B and the pinned app-server binary."""

import hmac
import http.server
import json
import os
import queue
import secrets
import select
import socket
import time
import subprocess as sp
import sys
import tempfile
import threading
from contextlib import ExitStack
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from isolation import offline_account, offline_client
from runner import run_check

MODEL = "gpt-6.3-astra"
DEADLINE = 15
SNAPSHOT = {
    "boxes.py": b"def count(n): return (max(0, n) + 11) // 12\n",
    "report.py": b"from boxes import count\ndef label(n): return str(count(n))\n",
    "check.py": b"from report import label\nassert label(-1)=='0' and label(13)=='2'\n",
}


def check_process_policy(root, binary, secret):
    # Check the actual kernel policy before launching either process or any threads.
    scratch = root / "probe"
    scratch.mkdir()
    for account_side in (True, False):
        pid = os.fork()
        if pid == 0:
            try:
                os.closerange(3, 1 << 20)
                if account_side:
                    offline_account()
                    denied = [lambda: socket.socket(), lambda: socket.socket(socket.AF_UNIX)]
                else:
                    offline_client(scratch, binary, 1)
                    (scratch / "allowed").write_text("ok")
                    denied = [secret.read_bytes, lambda: secret.write_bytes(b""),
                              lambda: socket.socket(socket.AF_UNIX),
                              lambda: socket.socket(socket.AF_INET, socket.SOCK_DGRAM),
                              lambda: os.execv("/bin/false", ["false"])]
                for attempt in denied:
                    try:
                        attempt()
                    except PermissionError:
                        continue
                    os._exit(2)
            except BaseException:
                os._exit(3)
            os._exit(0)
        assert os.waitpid(pid, 0)[1] == 0, "unexpected process authority"


def isolation_checks(root, binary):
    secret = root / "private"
    secret.write_bytes(secrets.token_bytes(16))
    original = secret.read_bytes()
    check_process_policy(root, binary, secret)
    assert run_check(SNAPSHOT) == "exited_zero"
    assert run_check({**SNAPSHOT, "boxes.py": b"def count(n): return 0"}) == "failed"
    for name in (".git/config", "sub/file.py", "../file.py"):
        try:
            run_check({**SNAPSHOT, name: b""})
        except ValueError:
            continue
        raise AssertionError("unexpected file accepted")
    probe = f"""
import os, socket, sys
assert set(os.environ) <= {{'LANG', 'LC_CTYPE'}}
outside = {str(secret)!r}
for action in (lambda: open(outside), lambda: open(outside,'w'),
               lambda: open('/proc/self/environ'), lambda: open('created','w'),
               lambda: open('check.py','a'), lambda: os.chmod(outside,0),
               lambda: os.link(outside,'linked'), lambda: os.symlink(outside,'linked'),
               lambda: os.fork(), lambda: os.execv('/bin/false',['false']),
               lambda: socket.socket(), lambda: socket.socket(socket.AF_UNIX),
               lambda: socket.socket(socket.AF_INET,socket.SOCK_DGRAM)):
    try: action()
    except PermissionError: continue
    raise AssertionError('unexpected authority')
for fd in range(3,32):
    try: os.fstat(fd)
    except OSError: continue
    raise AssertionError('inherited descriptor')
"""
    assert run_check({"check.py": probe.encode()}) == "exited_zero"
    assert secret.read_bytes() == original
    assert run_check({"check.py": b"while True: pass"}) in ("failed", "timeout")
    print("PASS read-only snapshot, regression, network, process, environment, files and deadline")


def account(root, mode, *args):
    return sp.Popen(["/usr/bin/node", "--no-warnings", str(HERE / "fixture.mjs"), mode, *args],
                    cwd=root, env=dict(PATH="/usr/bin:/bin", HOME=str(root), TMPDIR=str(root)),
                    stdin=sp.PIPE, stdout=sp.PIPE, text=True, preexec_fn=offline_account)


def crash_check(root):
    journal = root / "crash"
    journal.mkdir()
    until = str(int(time.time()) + 300)
    with account(journal, "interrupt", until) as first:
        try:
            assert select.select([first.stdout], [], [], DEADLINE)[0]
            assert first.stdout.readline().strip() == "reserved"
        finally:
            first.kill()
    with account(journal, "recover", until) as second:
        assert second.wait(timeout=DEADLINE) == 0
    print("PASS killed broker retained its pending reservation across restart")


def terminal(text, usage, count):
    message = dict(id=f"msg_{count}", type="message", role="assistant", status="completed",
                   content=[dict(type="output_text", text=text, annotations=[])])
    start = dict(id=f"resp_{count}", object="response", model=MODEL, status="in_progress", output=[])
    yield dict(type="response.created", response=start)
    yield dict(type="response.in_progress", response=start)
    yield dict(type="response.output_item.added", output_index=0,
               item=dict(message, status="in_progress", content=[]))
    yield dict(type="response.output_text.delta", item_id=message["id"], output_index=0,
               content_index=0, delta=text)
    yield dict(type="response.output_item.done", output_index=0, item=message)
    tokens = dict(input_tokens=usage["input"], output_tokens=usage["output"],
                  total_tokens=usage["input"] + usage["output"],
                  input_tokens_details={"cached_tokens": usage.get("cached", 0)},
                  output_tokens_details={"reasoning_tokens": usage.get("reasoning", 0)})
    yield dict(type="response.completed",
               response=dict(start, status="completed", output=[message], usage=tokens))


def read_reply(pipe):
    """A private, newline-delimited result. A closed pipe is never an answer."""
    line = pipe.readline(32769)
    if not isinstance(line, str) or not line or len(line) > 32768 or not line.endswith("\n"):
        return None
    try:
        reply = json.loads(line)
    except (ValueError, RecursionError):
        return None
    if not isinstance(reply, dict) or "state" not in reply:
        return None
    if reply["state"] != "ready":
        return {"state": "denied"}
    usage, text = reply.get("usage"), reply.get("text")
    if (not isinstance(text, str) or not 0 < len(text.encode()) <= 4096
            or not isinstance(usage, dict) or not reply.get("ledger")
            or any(type(usage.get(k)) is not int or usage[k] < 0 for k in ("input", "output"))
            or any(type(usage.get(k, 0)) is not int or usage.get(k, 0) < 0 for k in ("cached", "reasoning"))):
        return None
    return reply


class Bridge(http.server.BaseHTTPRequestHandler):
    """Only the temporary loopback capability reaches this synthetic responder."""

    def log_message(self, *args):
        pass

    def setup(self):
        super().setup()
        self.connection.settimeout(3)

    def do_POST(self):
        try:
            self.respond()
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            # The isolated client can disappear during shutdown. Never resend.
            self.close_connection = True

    def respond(self):
        s = self.server
        if (self.path != "/v1/responses" or self.headers.get("originator") != "AtomOS"
                or len(self.headers.get_all("Authorization", [])) != 1
                or not hmac.compare_digest(self.headers["Authorization"].encode(), ("Bearer " + s.capability).encode())
                or self.headers.get("Transfer-Encoding") or len(self.headers.get_all("Content-Length", [])) != 1):
            return self.send_error(403)
        length = self.headers["Content-Length"]
        if not length.isdecimal() or len(length) > 6 or not 0 < int(length) <= 262144:
            return self.send_error(413)
        raw = self.rfile.read(int(length))
        if len(raw) != int(length) or s.capability.encode() in raw:
            return self.send_error(400)
        if s.single and s.attempted:
            return self.send_error(403)
        s.attempted = True
        body = json.loads(raw)
        try:
            s.account.stdin.write(json.dumps(dict(id=f"request_{len(s.ledger)}", body=body)) + "\n")
            s.account.stdin.flush()
            result = read_reply(s.account.stdout)
        except (OSError, ValueError):
            result = None
        if result is None:
            return self.send_error(502, "No usable broker response")
        if result["state"] != "ready":
            return self.send_error(403)
        s.ledger.append(result["ledger"])
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for seq, event in enumerate(terminal(result["text"], result["usage"], len(s.ledger))):
            event["sequence_number"] = seq
            self.wfile.write(("event: " + event["type"] + "\ndata: " + json.dumps(event) + "\n\n").encode())


def launch(binary, folder, port, capability):
    provider = "openai_chatgpt_plan"
    options = dict(name="Offline fixture", base_url=f"http://127.0.0.1:{port}/v1",
                   env_key="FIXTURE_CAPABILITY", wire_api="responses", requires_openai_auth=False,
                   supports_websockets=False, request_max_retries=0, stream_max_retries=0)
    config = {"shell_environment_policy.inherit": "none", "model_provider": provider,
              "analytics.enabled": False, "check_for_update_on_startup": False,
              "web_search": "disabled", "features.shell_snapshot": False}
    config.update({f"model_providers.{provider}.{k}": v for k, v in options.items()})
    command = [str(binary), "app-server", "--listen", "stdio://"]
    for key, value in config.items():
        command.extend(["-c", key + "=" + json.dumps(value)])
    env = dict(PATH="/usr/bin:/bin", HOME=str(folder), CODEX_HOME=str(folder / ".codex"),
               LANG="C.UTF-8", TMPDIR=str(folder), FIXTURE_CAPABILITY=capability,
               RUST_LOG="error", NO_COLOR="1", TERM="dumb")
    return sp.Popen(command, cwd=folder, env=env, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL,
                    preexec_fn=lambda: offline_client(folder, binary, port), start_new_session=True)


class Client:
    def __init__(self, process):
        self.p = process
        self.inbox = queue.Queue()
        self.counter = 0
        self.answers = []

        def pump():
            for raw in process.stdout:
                self.inbox.put(json.loads(raw))
            self.inbox.put(None)

        threading.Thread(target=pump, daemon=True).start()

    def send(self, item):
        self.p.stdin.write((json.dumps(item) + "\n").encode())
        self.p.stdin.flush()

    def receive(self):
        item = self.inbox.get(timeout=DEADLINE)
        if item is None:
            raise RuntimeError("app-server closed")
        if "method" in item and "id" in item:
            self.send(dict(id=item["id"], error=dict(code=-32601, message="disabled")))
            raise RuntimeError("unrequested tool or approval")
        if item.get("method") == "item/completed":
            event = item["params"]["item"]
            if event["type"] == "agentMessage":
                self.answers.append(event["text"])
        return item

    def rpc(self, name, **params):
        self.counter += 1
        self.send(dict(method=name, id=self.counter, params=params))
        while True:
            item = self.receive()
            if item.get("id") == self.counter:
                if "error" in item:
                    raise RuntimeError("app-server refused " + name)
                return item["result"]

    def turn(self, tid, prompt):
        start = self.rpc("turn/start", threadId=tid, input=[dict(type="text", text=prompt)], effort="low")
        while True:
            event = self.receive()
            if event.get("method") == "turn/completed":
                turn = event["params"]["turn"]
                assert turn["id"] == start["turn"]["id"] and turn["status"] == "completed"
                return


def exercise(root, binary, peer_account=None, check=run_check, *, single=False, project_prompt=None):
    folder = root / "client"
    folder.mkdir()
    (folder / ".codex").mkdir()
    with ExitStack() as stack:
        broker = peer_account
        if broker is None:
            broker = stack.enter_context(account(root, "stdio"))
            stack.callback(broker.stdin.close)
            assert broker.stdout.readline().strip() == "ready"
        server = stack.enter_context(http.server.HTTPServer(("127.0.0.1", 0), Bridge))
        port = server.server_port
        server.capability = secrets.token_hex(32)
        server.account, server.ledger = broker, []
        server.single, server.attempted = single, False
        process = stack.enter_context(launch(binary, folder, port, server.capability))
        stack.callback(process.stdin.close)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        stack.callback(server.shutdown)
        # A different local client cannot consume the grant.
        with socket.create_connection(("127.0.0.1", port), timeout=3) as peer:
            peer.sendall(b"POST /v1/responses HTTP/1.0\r\noriginator: AtomOS\r\nContent-Length: 0\r\n\r\n")
            assert b" 403 " in peer.recv(256)
            while peer.recv(512):
                pass
        assert not server.ledger
        client = Client(process)
        client.rpc("initialize", clientInfo=dict(name="AtomOS", title="AtomOS", version="0.1.0"))
        client.send(dict(method="initialized", params={}))
        info = client.rpc("thread/start", model=MODEL, cwd=str(folder), approvalPolicy="never",
                          sandbox="read-only", modelProvider="openai_chatgpt_plan")
        tid = info["thread"]["id"]
        if project_prompt is not None:
            if not single or not 0 < len(project_prompt.encode()) <= 2048:
                raise ValueError("invalid project turn")
            client.turn(tid, project_prompt)
            if len(client.answers) != 1 or server.ledger != ["settled"]:
                raise RuntimeError("expected a single settled response")
            return client.answers[0]
        if single:
            client.turn(tid, "Reply with only the digit for 8 minus 3.")
            if client.answers != ["5"] or server.ledger != ["matched"]:
                raise RuntimeError("qualification did not match")
            return
        client.turn(tid, "Which approved fixture check?")
        assert client.answers == ["PACKING"]
        # Host policy selects a fixed snapshot. No command comes from the model.
        assert check(SNAPSHOT) == "exited_zero"
        client.turn(tid, "The fixed fixture exited zero. Acknowledge.")
        assert client.answers == ["PACKING", "RECORDED"]
        assert server.ledger == [dict(state="ready", calls=i, retained=3072 + i * 24) for i in (1, 2)]
    if peer_account is None:
        assert broker.returncode == 0
    print("PASS two Codex turns, host-selected check and separate broker accounting")


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or os.getuid() == 0 or len(sys.argv) != 2:
        sys.exit("Run unprivileged with python3 -I -B test_offline.py /path/to/codex")
    os.umask(0o077)
    binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory(dir="/tmp") as directory:
        root = Path(directory)
        isolation_checks(root, binary)
        with account(root, "test") as test:
            assert test.wait(timeout=DEADLINE) == 0
        print("PASS disposable account, grants, holds, stops, replay and limit pauses")
        crash_check(root)
        exercise(root, binary)
