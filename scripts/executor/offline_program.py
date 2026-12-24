"""Disposable implementation loop. Only a local simulated transport is available."""
import io
import json
import os
from pathlib import Path
from types import SimpleNamespace
import tempfile

from test_offline import exercise


def turn(prompt, reply):
    """Pass a synthetic reply through the isolated App Server on loopback."""
    binary = Path(os.environ["ATOMOS_CODEX_TEST"]).resolve(strict=True)
    frame = dict(state="ready", usage=dict(input=17, output=27), ledger="settled",
                 text=json.dumps(reply, separators=(",", ":")))
    broker = SimpleNamespace(stdin=io.StringIO(),
                             stdout=io.StringIO(json.dumps(frame) + "\n"))
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
        result = exercise(Path(tmp), binary, peer_account=broker,
                          single=True, project_prompt=prompt)
    request = json.loads(broker.stdin.getvalue())["body"]
    if request["input"][-1]["content"][-1]["text"] != prompt or frame["text"] != result:
        raise ValueError("unexpected simulated exchange")
    return json.loads(result)


def run(control, wait, fixture):
    """Drive only the current reviewed fixture. Never infer success on a lost reply."""
    scope = control()
    task = scope["task"]
    for _ in range(2):
        if scope["task"] != task or scope["authorized_requests"] != 0 or scope["simulated"] is not True:
            raise ValueError("unexpected scope")
        if scope["state"] not in ("preview", "repair"):
            return scope
        prompt = scope["prompt"]
        if not 0 < len(prompt.encode()) <= 2048:
            raise ValueError("outside offline turn limit")
        code = turn(prompt, fixture(scope["state"]))
        queued = control(simulation=dict(target=scope["target"], code=code))
        if queued["state"] != "candidate" or queued["task"] != task:
            raise ValueError("unexpected job")
        wait()
        scope = control()
    if scope["task"] != task or scope["state"] in ("preview", "repair"):
        raise ValueError("unexpected final status")
    return scope
