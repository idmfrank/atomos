"""One hosted catalog action. No network access is required by the catalog."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import socket
import stat
import struct
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from github_provision import (GitHub, Ledger, Policy, Provisioner, Refused,
                              SHA, SLUG, duplicate_free, require)

PERMISSIONS = {"repository_creation": "write", "contents": "read", "metadata": "read"}


def protected(path, credential=False):
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as f:
        st = os.fstat(f.fileno())
        require(stat.S_ISREG(st.st_mode) and st.st_nlink == 1 and st.st_uid in (0, os.geteuid())
                and stat.S_IMODE(st.st_mode) in (0o400, 0o440, 0o600, 0o640))
        if credential:
            require(os.fstatvfs(f.fileno()).f_flag & os.ST_RDONLY)
        raw = f.read(16385)
        require(0 < len(raw) == st.st_size <= 16384)
        return raw


def get(api, path):
    status, value = api.request("GET", path)
    require(status == 200, "read refused")
    return value


def installation(app, policy, record, repository_id=None):
    require(policy.enabled and record["owner_id"] == policy.owner_id)
    info = get(app, "/app")
    require(info["id"] == record["app_id"] and info["slug"] == record["slug"]
            and info["owner"]["id"] == policy.owner_id
            and info["owner"]["login"] == policy.owner_login
            and not info.get("public", False) and not info.get("events"))
    item, = get(app, "/app/installations")
    account = item["account"]
    require(item["app_id"] == record["app_id"] and item["target_type"] == "User"
            and account["id"] == policy.owner_id and account["login"] == policy.owner_login
            and item["repository_selection"] == "selected" and item["suspended_at"] is None
            and ({"metadata": "read"} | item["permissions"]) == PERMISSIONS and type(item["id"]) is int)
    grant = {"permissions": {"contents": "read"}}
    if repository_id is None:
        grant["permissions"]["repository_creation"] = "write"
    else:
        require(type(repository_id) is int and repository_id > 0)
        grant["repository_ids"] = [repository_id]
    status, result = app.request("POST", f"/app/installations/{item['id']}/access_tokens", grant)
    require(status == 201 and ({"metadata": "read"} | result["permissions"]) == (grant["permissions"] | {"metadata": "read"}))
    if repository_id is not None:
        repo, = result["repositories"]
        require(repo["id"] == repository_id)
    return GitHub(result["token"])


def connect(policy, repository_id):
    import jwt
    path = Path(os.environ["CREDENTIALS_DIRECTORY"]) / "registration"
    record = json.loads(protected(path, True), object_pairs_hook=duplicate_free)
    now = int(time.time())
    auth = jwt.encode({"iat": now-60, "exp": now+240, "iss": str(record["app_id"])},
                      record["key"], algorithm="RS256")
    return installation(GitHub(auth), policy, record, repository_id)


class AppProvisioner(Provisioner):
    # Installation tokens have no /user. connect checks the app and installation
    # against the same immutable personal account before issuing this token.
    def _identity(self):
        require(self.policy.enabled)


def snapshot(api, policy, job):
    root = f"/repos/{policy.owner_login}/{job['slug']}"
    repo = get(api, root)
    require(repo["id"] == job["repository_id"] and repo["private"] is True
            and repo["visibility"] == "private" and repo["default_branch"] == "main"
            and repo["full_name"] == root[len("/repos/"):]
            and repo["owner"]["login"] == policy.owner_login
            and repo["owner"]["id"] == policy.owner_id)
    ref = get(api, root + "/git/ref/heads/main")
    require(ref["ref"] == "refs/heads/main" and ref["object"]["type"] == "commit"
            and ref["object"]["sha"] == job["tip"])
    return root + "/git/"


def check_readme(api, policy, job):
    """Materialize only the approved regular file. No repository code is run."""
    require(SHA.fullmatch(job["tip"]))
    root = snapshot(api, policy, job)
    commit = get(api, root + "commits/" + job["tip"])
    tree_id = commit["tree"]["sha"]
    require(commit["sha"] == job["tip"] and SHA.fullmatch(tree_id))
    tree = get(api, root + "trees/" + tree_id)
    require(tree["sha"] == tree_id and tree["truncated"] is False)
    entry, = (v for v in tree["tree"] if v["path"] == "README.md")
    require(entry["mode"] == "100644" and entry["type"] == "blob"
            and SHA.fullmatch(entry["sha"]) and 0 < entry["size"] <= 65536)
    obj = get(api, root + "blobs/" + entry["sha"])
    require(obj["sha"] == entry["sha"] and obj["encoding"] == "base64")
    raw = base64.b64decode(obj["content"].replace("\n", ""), validate=True)
    require(len(raw) == obj["size"] == entry["size"] and raw.decode("utf-8").strip())
    require(hashlib.sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == entry["sha"])
    with tempfile.TemporaryDirectory(prefix="readme-") as work:
        path = Path(work) / "README.md"
        with path.open("xb") as out:
            out.write(raw)
        observed = path.read_bytes()
        require(observed == raw)
        evidence = hashlib.sha256(observed).hexdigest()
    snapshot(api, policy, job)
    return evidence

def dispatch(call, ledger, raw, issue=connect):
    cfg = json.loads(raw, object_pairs_hook=duplicate_free)
    policy = Policy(cfg["owner_login"], cfg["owner_id"], cfg["enabled"])
    require(policy.enabled and cfg["expires_at"] > time.time())

    def rpc(op, **args):
        value = call(dict(op=op, **args))
        require(value["policy"] == hashlib.sha256(raw).hexdigest())
        return value

    job = rpc("next")
    op = job["op"]
    if op == "idle":
        return op
    require(SLUG.fullmatch(job["slug"]) and cfg.get("only_slug") in (None, job["slug"]))
    lease = job["lease"]
    if op == "check":
        evidence = None
        try:
            api = issue(policy, job["repository_id"])
            evidence = check_readme(api, policy, job)
        finally:
            rpc("checked", lease=lease, sha256=evidence)
        return "checked"
    require(op in ("create", "reconcile"))
    key = job["key"]
    state = "blocked" if op == "create" else "unknown"
    fields = {}
    try:
        stored = ledger.row(key)
        if stored is not None:
            require((stored["owner_login"], stored["owner_id"], stored["slug"]) ==
                    (policy.owner_login, policy.owner_id, job["slug"]))
            state = "unknown"
        api = issue(policy, None)
        service = AppProvisioner(policy, ledger, api)

        def permit():
            require(rpc("permit", lease=lease)["state"] == "recorded")

        if op == "create" and stored is None:
            state = "unknown"
            result = service.create(key, job["slug"], permit=permit)
        else:
            require(stored is not None)
            if stored["state"] == "verified":
                # Lost catalog acknowledgment. Revalidate the original base.
                snapshot(api, policy, dict(stored))
                result = ledger.receipt(key)
            elif stored["state"] in ("blocked", "conflict", "prepared"):
                result = {"state": "blocked"}
            else:
                result = service.reconcile(key)
        state = result["state"]
        if state == "verified":
            fields = dict(repository_id=result["repository_id"], tip=result["tip"])
        elif state != "unknown":
            state = "blocked"
    finally:
        rpc("finish", lease=lease, state=state, **fields)
    return state


def catalog(path, request):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(12)
        sock.connect(str(path))
        pid, uid, _ = struct.unpack("3i", sock.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
        require(uid == 0 and pid == 1)
        sock.sendall(json.dumps(request).encode())
        sock.shutdown(socket.SHUT_WR)
        with sock.makefile("rb") as file:
            reply = file.read(4097)
        require(len(reply) <= 4096)
        return json.loads(reply, object_pairs_hook=duplicate_free)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--socket", type=Path, required=True)
    parser.add_argument("--policy", type=Path, required=True)
    parser.add_argument("--state", type=Path, required=True)
    args = parser.parse_args()
    ledger = Ledger(args.state)
    try:
        outcome = dispatch(lambda request: catalog(args.socket, request), ledger, protected(args.policy))
        if outcome != "idle":
            print(outcome)
    finally:
        ledger.close()


if __name__ == "__main__":
    try:
        main()
    except Exception:
        sys.exit("Hosted action incomplete. Inspect the catalog before continuing.")
