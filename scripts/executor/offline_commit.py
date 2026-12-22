"""Single-use offline adapter. No account, network provider, tools or checkout."""

import http.server
import io
import json
from pathlib import Path
import secrets
import subprocess as sp
import tempfile
import threading
from types import SimpleNamespace

import test_offline as app
from tool_cache import ensure


class Fixture:
    def __init__(self, prompt, response):
        self.prompt, self.response = prompt, response
        self.calls = 0

    def write(self, line):
        request = json.loads(line)
        body = request["body"]
        item = body["input"][-1]
        if (self.calls or request["id"] != "request_0" or body["model"] != app.MODEL
                or body["stream"] is not True or body["store"] is not False
                or item["role"] != "user" or item["type"] != "message"
                or len(item["content"]) != 1 or item["content"][0]["text"] != self.prompt):
            raise RuntimeError("unexpected client request")
        self.calls += 1

    def flush(self):
        pass


def propose(binary, prompt, response, *, planning=False):
    if not 0 < len(response.encode()) <= 4096 or len(prompt.encode()) > (4096 if planning else 2048):
        raise ValueError("out of bounds")
    fixture = Fixture(prompt, response)
    envelope = dict(state="ready", ledger="fixture", text=response, usage=dict(input=1, output=1))
    with tempfile.TemporaryDirectory() as temp, http.server.HTTPServer(("127.0.0.1", 0), app.Bridge) as server:
        folder = Path(temp)
        (folder / ".codex").mkdir()
        server.capability = secrets.token_hex(32)
        server.account = SimpleNamespace(stdin=fixture, stdout=io.StringIO(json.dumps(envelope) + "\n"))
        server.ledger, server.single, server.attempted = [], True, False
        with app.launch(binary, folder, server.server_port, server.capability) as process:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                client = app.Client(process)
                client.rpc("initialize", clientInfo=dict(name="AtomOS", title="AtomOS", version="0.1.0"))
                client.send(dict(method="initialized", params={}))
                thread = client.rpc("thread/start", model=app.MODEL, cwd=str(folder),
                                    approvalPolicy="never", sandbox="read-only",
                                    modelProvider="openai_chatgpt_plan")
                client.turn(thread["thread"]["id"], prompt)
                if client.answers != [response] or fixture.calls != 1 or server.ledger != ["fixture"]:
                    raise RuntimeError("unexpected completion")
                return client.answers[0]
            finally:
                server.shutdown()
                process.stdin.close()
                try:
                    process.wait(timeout=4)
                except sp.TimeoutExpired:
                    process.kill()


def rehearse_plan(catalog, projects, anchor, source, cache, pin, reply, *, package=None):
    """One local App Server exchange with a synthetic response and no live credentials."""
    def control(**extra):
        frame = dict(source, **extra)
        return json.loads(sp.check_output([projects, "--planning-rehearsal", anchor],
                          cwd=catalog, env={}, input=json.dumps(frame).encode(), timeout=10))

    if set(source) != {"project", "source", "source_revision"}:
        raise ValueError("invalid selection")
    preview = control()
    if preview["state"] == "simulated":
        return preview
    if (pin.name != "codex" or preview["state"] != "preview"
            or preview["authorized_requests"] != 0):
        raise ValueError("not a rehearsal")
    binary, _ = ensure(cache, pin, package=package, offline=True)
    text = propose(binary, preview["prompt"], reply, planning=True)
    return control(completion=dict(binding=preview["binding"], response=text))


def dispatch(catalog, projects, anchor, cache, pin, reply, *, package=None, allow_tool_download=False):
    """Consume at most one eligible local job. Call only with a synthetic workspace."""
    def control(kind, **kwargs):
        return json.loads(sp.check_output([projects, "--commit-control", anchor], cwd=catalog,
                          env={}, input=json.dumps(dict(kind=kind, **kwargs)).encode(), timeout=10))

    job = control("next")
    if job is None:
        return "idle"
    if pin.name != "codex":
        raise ValueError("wrong client")
    try:
        binary, installed = ensure(cache, pin, package=package, offline=not allow_tool_download)
    except (OSError, ValueError):
        control("tool", **job, state="unavailable")
        return "waiting"
    control("tool", **job, state="installed" if installed else "ready")
    request = control("claim", **job)
    try:
        text = propose(binary, request["prompt"], reply)
    except Exception:
        control("stop", **job)
        raise
    control("answer", **job, text=text)
    return "simulated"
