"""Exercise owner decisions and the private pipe without provider access."""

import io
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from owner_guard import enter
from owner_service import decision, exchange, policy
from test_qualification import stage, no_network
import test_offline as client


def run(binary, root):
    folder = stage(root).parent
    shutil.copyfile(HERE / "owner-pipe.mjs", folder / "owner-pipe.mjs")
    modules = folder.parent / "auth/node_modules"
    pinned = modules.resolve(strict=True)
    modules.unlink()
    shutil.copytree(pinned, modules)
    vault = root / "account"
    seed = """
import { fixture, pass } from './session-fixture.mjs';
import { chatGrant } from './chat-grant.mjs';
const dir = process.argv[1];
const approval = await fixture(dir);
const rpc = a => a.kind === 'inspect' ? { phase: 'closed', approval, serial: 0 }
  : { phase: 'ready', grant: a.grant };
await chatGrant({ dir, pass, project: 'a'.repeat(32), rpc, limit: 1,
  operation: { includedOnly: true, stopped: () => false, confirm: r => r.grant } });
"""
    sp.run(["/usr/bin/node", "--input-type=module", "-e", seed, vault], check=True,
           cwd=folder.parent / "auth", preexec_fn=no_network, env={"PATH": "/usr/bin:/bin", "HOME": str(root)})
    with patch("socket.getaddrinfo", side_effect=AssertionError):
        assert policy(root, False) == ["127.0.0.2/32"]
    with patch("socket.getaddrinfo", return_value=[(0, 0, 0, "", ("127.0.0.1", 443))]):
        try:
            policy(root, True)
        except RuntimeError:
            pass
        else:
            raise AssertionError
    request = dict(id="request_0", body=dict(model=client.MODEL, stream=True, store=False, input=[
        dict(type="message", role="user", content=[
            dict(type="input_text", text="Reply with only the digit for 8 minus 3.")])]))
    frame = json.dumps(request).encode() + b"\n"

    def broker():
        return sp.Popen(["/usr/bin/python3", "-I", "-B", str(HERE / "test_owner.py"),
                         "fixture", str(folder)], stdin=sp.PIPE, stdout=sp.PIPE)

    def consent(terms):
        assert terms["prior_calls"] == 18
        with patch("builtins.input", return_value=""), patch("builtins.print"):
            assert not decision(terms)
        with patch("builtins.input", return_value="CODEX " + terms["decision"][:16]):
            return decision(terms)

    history = vault / "qualification-session.json"
    original = history.read_bytes()
    for allow in (False, True):
        secret = bytearray(b"disposable sdk policy passphrase")
        with broker() as child:
            assert child.stdout.readline() == ("confined %d\n" % os.getuid()).encode()
            if not allow:
                peer = SimpleNamespace(stdout=io.BytesIO(frame))
                assert exchange(child, peer, secret, lambda: True, lambda _: False) is None
                assert child.returncode and history.read_bytes() == original
            else:
                with sp.Popen(["/usr/bin/python3", "-I", "-B", str(HERE / "test_owner.py"),
                               "client", str(binary)], stdin=sp.PIPE, stdout=sp.PIPE) as peer:
                    assert exchange(child, peer, secret, lambda: True, consent)
                assert history.read_bytes() != original
            assert not any(secret)


if __name__ == "__main__":
    if not __debug__ or not sys.flags.isolated or not os.getuid() or len(sys.argv) not in (2, 3):
        sys.exit("Run isolated as a regular user with the trusted binary")
    os.umask(0o077)
    path = Path(sys.argv[-1]).resolve(strict=True)
    if sys.argv[1] == "fixture":
        enter(path, path.parents[1] / "account", "a" * 32, "rehearse")
    elif sys.argv[1] == "client":
        client.DEADLINE = 300
        with tempfile.TemporaryDirectory() as tmp:
            client.exercise(Path(tmp), path, SimpleNamespace(stdin=sys.stdout, stdout=sys.stdin), single=True)
        print("matched", flush=True)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            run(path, Path(tmp))
        print("PASS decline, synthetic renewal, consent, isolated SDK, saved usage and replay denial")
