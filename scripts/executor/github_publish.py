"""One autonomous GitHub delivery. Run under a project-specific service identity."""
import base64
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import signal
import socket
import stat
import subprocess
import sys
import tempfile

GIT = "/usr/bin/git"


def require(ok):
    if not ok:
        raise ValueError("publication refused")


def valid_hex(value, size):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{%d}" % size, value)


def policy(config):
    require(set(config) == {"project", "repository", "base", "app_id", "installation_id", "repository_id", "visibility"})
    require(valid_hex(config["project"], 32))
    require(all(type(config[k]) is int and 0 < config[k] < 2**63
                for k in ("app_id", "installation_id", "repository_id")))
    require(config["visibility"] in ("private", "public"))
    path = config["repository"]
    require(re.fullmatch(r"[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,37}[a-zA-Z0-9])?/[a-zA-Z0-9_][a-zA-Z0-9_.-]{0,99}", path))
    require(not path.lower().endswith((".git", ".")) and ".." not in path)
    require(config["base"] == "empty" or valid_hex(config["base"], 40))
    canonical = json.dumps(config, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(("github-app-create-v1\n" + canonical).encode()).hexdigest()


def frame(config, op, **args):
    return {"project": config["project"], "policy": policy(config), "action": {"op": op, **args}}


def channel(path, request, timeout=12):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(timeout)
        client.connect(str(path))
        client.sendall(json.dumps(request).encode() + b"\n")
        client.shutdown(socket.SHUT_WR)
        with client.makefile("rb") as pipe:
            limit = 262144 if request.get("action", {}).get("op") == "next" else 65536
            data = pipe.read(limit + 1)
            require(0 < len(data) <= limit)
            result = json.loads(data)
            require(len(data) <= 65536 or result.get("application") is True)
            return result


def api(path, bearer, body=None):
    """Fixed origin, verified TLS, bounded responses and no redirects or retries."""
    import http.client
    import ssl
    conn = http.client.HTTPSConnection("api.github.com", timeout=8, context=ssl.create_default_context())
    try:
        headers = {"Authorization": "Bearer " + bearer, "User-Agent": "AtomOS-Publisher",
                   "Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2026-03-10"}
        if body is not None:
            headers["Content-Type"] = "application/json"
            conn.request("POST", path, json.dumps(body), headers)
        else:
            conn.request("GET", path, headers=headers)
        response = conn.getresponse()
        require(response.status == (201 if body is not None else 200))
        raw = response.read(131073)
        require(len(raw) <= 131072)
        return json.loads(raw)
    finally:
        conn.close()


def app_jwt(config, signing_key):
    import time
    def encode(raw):
        return base64.urlsafe_b64encode(raw).rstrip(b"=")
    now = int(time.time())
    claims = {"iat": now - 60, "exp": now + 300, "iss": str(config["app_id"])}
    body = encode(b'{"alg":"RS256","typ":"JWT"}') + b"." + encode(json.dumps(claims).encode())
    signature = subprocess.run(["/usr/bin/openssl", "dgst", "-sha256", "-sign", signing_key,
                                "-passin", "pass:"], env={}, input=body, stdout=subprocess.PIPE,
                               stderr=subprocess.DEVNULL, check=True, timeout=4).stdout
    return (body + b"." + encode(signature)).decode("ascii")


def narrow(permissions):
    require(permissions.get("contents") == "write" and permissions.get("metadata", "read") == "read")
    require(set(permissions) <= {"contents", "metadata"})


def issue(config, request, signing_key, *, shared=False):
    """Trusted issuer only. The client cannot select a URL, repository or permissions."""
    require(request == {"policy": policy(config)})
    return installation_token(config, signing_key, shared, {"contents":"write"})


def issue_work(rule, request, signing_key):
    """Separate work socket. The caller chooses neither installation nor repository."""
    require(request == {"intent": "read"} or (request == {"intent": "draft"} and rule["drafts"] is True))
    require(type(rule["owner_id"]) is int and rule["owner_id"] > 0)
    config = {k: rule[k] for k in ("app_id", "installation_id", "repository_id", "repository")}
    config["visibility"] = "private"
    require(all(type(config[k]) is int and config[k] > 0 for k in ("installation_id", "repository_id", "app_id")))
    write = request["intent"] == "draft"
    return installation_token(config, signing_key, True, dict(contents="write" if write else "read",
                              pull_requests="write" if write else "read", issues="read"), rule["owner_id"])


def installation_token(config, signing_key, shared, permissions, owner_id=None):
    from datetime import datetime, timezone
    jwt = app_jwt(config, signing_key)
    endpoint = "/app/installations/" + str(config["installation_id"])
    installation = api(endpoint, jwt)
    require(installation["id"] == config["installation_id"] and installation["app_id"] == config["app_id"])
    require(installation["repository_selection"] == "selected" and installation["suspended_at"] is None)
    require(installation["account"]["login"].lower() == config["repository"].split("/")[0].lower())
    actual = {"metadata":"read"} | installation["permissions"]
    expanded = dict(contents="write", metadata="read", pull_requests="write", issues="read")
    if owner_id is not None:
        require(installation["account"]["id"] == owner_id and installation["target_type"] == "User")
        require(shared and actual == expanded)
    elif not shared or actual != expanded:
        narrow(actual)
    grant = api(endpoint + "/access_tokens", jwt, {
        "repository_ids": [config["repository_id"]], "permissions": permissions})
    require(({"metadata":"read"} | grant["permissions"]) == ({"metadata":"read"} | permissions))
    token = grant["token"]
    require(re.fullmatch(r"[A-Za-z0-9_=.\-]{20,8192}", token))
    ttl = datetime.fromisoformat(grant["expires_at"]) - datetime.now(timezone.utc)
    require(180 < ttl.total_seconds() <= 3660)
    if "repositories" in grant:
        require([r["id"] for r in grant["repositories"]] == [config["repository_id"]])
    listing = api("/installation/repositories?per_page=2", token)
    require(listing["total_count"] == 1 and len(listing["repositories"]) == 1)
    repo = listing["repositories"][0]
    require(repo["id"] == config["repository_id"] and repo["full_name"] == config["repository"])
    require(repo["visibility"] == config["visibility"] and not repo["archived"] and not repo["disabled"])
    return {"token": token}


def transport(config, root, issuer):
    token = issuer({"policy": policy(config)})["token"]
    require(re.fullmatch(r"[A-Za-z0-9_=.\-]{20,8192}", token))
    url = "https://github.com/" + config["repository"] + ".git"
    encoded = base64.b64encode(("x-access-token:" + token).encode()).decode("ascii")
    # Private, short-lived runtime storage, never inside the project or a remote URL.
    auth = root / "auth.config"
    with auth.open("x") as dst:
        os.fchmod(dst.fileno(), 0o600)
        dst.write('[http]\n    followRedirects = false\n    sslVerify = true\n')
        dst.write('[http "' + url + '"]\n    extraHeader = Authorization: Basic ' + encoded + '\n')
    return url, {"GIT_ALLOW_PROTOCOL": "https", "GIT_CONFIG_GLOBAL": str(auth)}


def bounds():
    resource.setrlimit(resource.RLIMIT_FSIZE, (67108864, 67108864))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


class Publisher:
    def __init__(self, root, remote, env):
        self.root, self.remote = root, remote
        self.env = {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
                    "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1",
                    "PATH": "/usr/bin:/bin", "HOME": str(root), "LC_ALL": "C", **env}
        self.git("init", "--bare", "--template=", "--initial-branch=main", ".")

    def git(self, *args, data=b"", binary=False):
        cmd = [GIT, "--no-replace-objects", "-c", "core.hooksPath=/dev/null",
               "-c", "gc.auto=0", "-c", "fetch.fsckObjects=true", *args]
        with tempfile.TemporaryFile(dir=self.root) as output:
            with subprocess.Popen(cmd, cwd=self.root, env=self.env, start_new_session=True,
                                  stdin=subprocess.PIPE, stdout=output, stderr=subprocess.DEVNULL,
                                  preexec_fn=bounds) as child:
                try:
                    child.communicate(data, timeout=25)
                except BaseException:
                    try:
                        os.killpg(child.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    raise
                require(child.returncode == 0 and output.tell() <= 65536)
            output.seek(0)
            return output.read() if binary else output.read().decode("ascii").strip()

    def lookup(self, ref):
        line = self.git("ls-remote", "--refs", self.remote, ref)
        if not line:
            return None
        oid, name = line.split("\t")
        require(name == ref and valid_hex(oid, 40))
        return oid

    def prepare(self, job, base, *, fetched=False):
        spec = job["payload"]
        guide = job.get("guide", False)
        branch = spec.get("synced_branch")
        if branch is not None:
            require(valid_hex(spec["base"], 40))
            require(re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_./-]{0,179}", branch))
            if fetched:
                require(branch == job["branch"])
            else:
                require(self.default_tip("refs/heads/" + branch) == spec["base"])
            base = spec["base"]
        if guide:
            require(not job.get("application") and valid_hex(spec["base"], 40))
            # A previously empty policy may have published this exact app.
            # Only an attested release under the same binding can advance it.
            require(base == spec["base"] or spec.get("released_base") is True)
            base = spec["base"]
            require(set(spec["files"]) == {"README.md"})
        require((spec["base"] == "unborn" and base == "empty") or
                (spec["base"] == base and valid_hex(base, 40)))
        if base == "empty":
            require(not self.git("ls-remote", self.remote))
            self.git("read-tree", "--empty")
            parents = []
        elif fetched:
            self.git("read-tree", base)
            parents = ["-p", base]
        else:
            require(self.git("ls-remote", self.remote, "HEAD") == base + "\tHEAD")
            self.git("fetch", "--no-tags", "--depth=1", "--no-recurse-submodules", self.remote, "HEAD")
            require(self.git("rev-parse", "FETCH_HEAD^{commit}") == base)
            self.git("read-tree", base)
            parents = ["-p", base]
        files = spec["files"]
        files = dict(files)
        if "README.md" in files:
            doc = files.pop("README.md")
            require(type(doc) is str and 0 < len(doc.encode()) <= (12288 if guide else 8192))
            require(not self.git("ls-files", "--", "README.md"))
        application = job.get("application", False)
        commit_key = job["task"]
        if guide:
            require(hashlib.sha256(doc.encode()).hexdigest() == spec["sha256"])
        elif application:
            commit_key = spec["preview"]
            require(valid_hex(commit_key, 64))
            if "preview.png" in files:
                require("README.md" in spec["files"] and not self.git("ls-files", "--", "preview.png"))
                picture = files.pop("preview.png")
                require(type(picture) is str and 114 <= len(picture) <= 49152
                        and re.fullmatch(r"89504e470d0a1a0a0000000d49484452[0-9a-f]+0000000049454e44ae426082", picture))
            count = (len(files) - 2) // 2
            require(1 <= count <= 5)
            limits = {"index.html": 65536, "tests.cjs": 16384}
            for n in range(1, count + 1):
                limits[f"brief/task-{n}.md"] = 4096
                limits[f"brief/openspec/specs/task-{n}/spec.md"] = 4096
            require(set(files) == set(limits))
            require(all(type(text) is str and 0 < len(text.encode()) <= limits[path]
                        for path, text in files.items()))
        else:
            require(len(files) == 6 and "preview" not in spec)
            for path in files:
                require(re.fullmatch(r"(?:rule_[a-z0-9_]+/(?:__init__|tests)\.py|"
                                     r"openspec/changes/add-[a-z0-9-]+/(?:design|proposal|tasks|specs/[a-z0-9-]+/spec)\.md)", path))
        for path, text in sorted(spec["files"].items()):
            raw = bytes.fromhex(text) if path == "preview.png" else text.encode()
            blob = self.git("hash-object", "-w", "--no-filters", "--stdin", data=raw)
            self.git("update-index", "--add", "--cacheinfo", "100644", blob, path)
        tree = self.git("write-tree")
        for who in ("AUTHOR", "COMMITTER"):
            self.env["GIT_" + who + "_NAME"] = "AtomOS"
            self.env["GIT_" + who + "_EMAIL"] = "worker@atomos.invalid"
            self.env["GIT_" + who + "_DATE"] = "@%d +0000" % spec["created"]
        message = "Implement approved project task " + commit_key + "\n"
        require(self.git("commit-tree", tree, *parents, data=message.encode()) == job["oid"])

    def read_guide(self, ref, oid):
        # A fresh object store cannot satisfy the fetch with prepared bytes.
        with tempfile.TemporaryDirectory(dir=self.root) as tmp:
            reader = Publisher(Path(tmp), self.remote, self.env)
            reader.git("fetch", "--no-tags", "--depth=1", "--no-recurse-submodules",
                       self.remote, ref)
            require(reader.git("rev-parse", "FETCH_HEAD^{commit}") == oid)
            require(reader.git("ls-tree", oid, "--", "README.md").startswith("100644 blob "))
            raw = reader.git("cat-file", "blob", oid + ":README.md", binary=True)
            require(0 < len(raw) <= 12288 and reader.lookup(ref) == oid)
            return hashlib.sha256(raw).hexdigest()

    def create(self, ref, oid):
        # Empty expected old value means the ref MUST be absent at receive time.
        self.git("push", "--porcelain", "--no-follow-tags", "--no-verify",
                 "--force-with-lease=" + ref + ":", self.remote, oid + ":" + ref)

    def default_tip(self, ref):
        # Verify the symbolic default, even when two branches have the same tip.
        rows = self.git("ls-remote", "--symref", self.remote, "HEAD").splitlines()
        require(len(rows) == 2 and rows[0] == "ref: " + ref + "\tHEAD")
        tip, head = rows[1].split("\t")
        require(head == "HEAD" and valid_hex(tip, 40))
        return tip

    def parents(self, oid):
        row = self.git("rev-list", "--parents", "-n1", oid).split()
        require(row[0] == oid)
        return row[1:]

    def advance(self, job, ref, source):
        """The only write is a compare-and-swap to a verified single child."""
        base, oid = job["payload"]["base"], job["oid"]
        require(self.parents(oid) == [base])
        require(self.lookup(source) == oid and self.default_tip(ref) == base)
        # An explicit expected old value also rejects deletion or rewind
        # between preflight and receive. No arbitrary history replacement.
        self.git("push", "--porcelain", "--no-follow-tags", "--no-verify",
                 "--force-with-lease=" + ref + ":" + base, self.remote, oid + ":" + ref)

    def verify_default(self, job, ref, configured_base):
        # A prior run or a human can already have completed this operation.
        # Never trust ancestry alone. A merge must have exactly our tree.
        with tempfile.TemporaryDirectory(dir=self.root) as tmp:
            reader = Publisher(Path(tmp), self.remote, self.env)
            tip = reader.default_tip(ref)
            oid, base = job["oid"], job["payload"]["base"]
            require(valid_hex(base, 40))
            reader.git("fetch", "--no-tags", "--depth=3", "--no-recurse-submodules",
                       self.remote, ref)
            require(reader.git("rev-parse", "FETCH_HEAD^{commit}") == tip)
            if tip != oid:
                require(reader.parents(tip) == [base, oid])
                require(reader.git("rev-parse", tip + "^{tree}") ==
                        reader.git("rev-parse", oid + "^{tree}"))
            require(reader.parents(oid) == [base])
            if job.get("guide"):
                raw = reader.git("cat-file", "blob", tip + ":README.md", binary=True)
                require(hashlib.sha256(raw).hexdigest() == job["payload"]["sha256"])
            reader.prepare(job, configured_base, fetched=True)
            require(reader.default_tip(ref) == tip)
            envelope = None
            if tip != oid:
                raw = reader.git("cat-file", "commit", tip, binary=True)
                require(len(raw) <= 4096 and b"\0" not in raw)
                envelope = raw.decode("utf-8")
            return tip, envelope


def merge_default(config, job, control, connect):
    key = {"task": job["task"], "oid": job["oid"]}
    source = "refs/heads/atomos-" + job["task"]
    claimed = job["state"] == "merging"

    def finish(tip, envelope=None):
        return control("finish_merge", **key, tip=tip, envelope=envelope)["state"]

    try:
        require(config["visibility"] == "private")
        branch = job["branch"]
        require(re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_./-]{0,179}", branch))
        ref = "refs/heads/" + branch
        require(ref != source)
        base = job["payload"]["base"]
        require(valid_hex(base, 40))
        remote = connect()
        remote.git("check-ref-format", ref)
        tip = remote.default_tip(ref)
        if tip == base and job["state"] == "merge_queued":
            require(remote.lookup(source) == job["oid"])
            remote.prepare(job, config["base"])
            require(remote.parents(job["oid"]) == [base])
            require(control("claim_merge", **key)["state"] == "merging")
            claimed = True
            try:
                remote.advance(job, ref, source)
            except (OSError, subprocess.SubprocessError, ValueError):
                pass  # Resolve an uncertain write from a fresh Git store only.
            tip = remote.default_tip(ref)
        if tip == base:
            return finish(None)
        verified = remote.verify_default(job, ref, config["base"])
    except (OSError, subprocess.SubprocessError):
        return "pending" if claimed else finish(None)
    except ValueError:
        return finish(None)
    return finish(*verified)


def deliver(config, rpc, connect):
    def control(op, **args):
        return rpc(frame(config, op, **args))

    job = control("next")
    state = job["state"]
    if state in ("idle", "held"):
        return state
    require(state in ("queued", "sending", "merge_queued", "merging", "checking_default") and job["repository"] == config["repository"])
    require(valid_hex(job["task"], 64) and valid_hex(job["oid"], 40))
    if state in ("merge_queued", "merging", "checking_default"):
        return merge_default(config, job, control, connect)
    key = {"task": job["task"], "oid": job["oid"]}
    ref = "refs/heads/atomos-" + key["task"]

    def finish(outcome, **evidence):
        return control("finish", **key, outcome=outcome, **evidence)["state"]

    try:
        if job.get("application") or job.get("guide"):
            require(config["visibility"] == "private")
        remote = connect()
        found = remote.lookup(ref)
        if state == "queued" and not found:
            remote.prepare(job, config["base"])
    except (OSError, subprocess.SubprocessError, ValueError):
        if state == "sending":
            # Keep the outstanding claim, and allow read-only reconciliation later.
            return "pending"
        return finish("held")
    if state == "queued":
        if found and found != key["oid"]:
            return finish("conflict")
        require(control("claim", **key)["state"] == "sending")
        if not found:
            try:
                remote.create(ref, key["oid"])
            except (OSError, subprocess.SubprocessError, ValueError):
                pass  # The server could have accepted the ref. Only read it back.
    try:
        current = remote.lookup(ref)
        if job.get("guide") and current == key["oid"]:
            sha = remote.read_guide(ref, current)
            require(valid_hex(sha, 64))
            return finish("published", readme_sha256=sha)
    except (OSError, subprocess.SubprocessError, ValueError):
        return "pending"
    return finish("published" if current == key["oid"] else "conflict" if current else "unknown")


def main():
    require(os.getuid() != 0 and sys.flags.isolated and len(sys.argv) >= 3)
    os.umask(0o077)
    mode, filename, *extra = sys.argv[1:]
    path = Path(filename)
    require(path.resolve() == path and path.stat().st_uid == 0 and not path.stat().st_mode & 0o022)
    with path.open("rb") as src:
        raw = src.read(4097)
        require(len(raw) <= 4096)
        config = json.loads(raw)
    policy(config)
    if mode == "sync-default":
        task, tip = extra
        require(config["visibility"] == "private" and valid_hex(task, 64) and valid_hex(tip, 40))
        raw = sys.stdin.buffer.read(4097)
        require(len(raw) <= 4096)
        print(json.dumps(frame(config, "sync_default", task=task, tip=tip,
                               envelope=raw.decode("utf-8") if raw else None)))
        return
    if mode in ("enable-merge", "disable-merge", "check-default"):
        require(config["visibility"] == "private")
        if mode == "check-default":
            branch, task, oid = extra
            print(json.dumps(frame(config, "check_default", branch=branch, task=task, oid=oid)))
        else:
            require(len(extra) == int(mode == "enable-merge"))
            print(json.dumps(frame(config, "configure_merge", branch=extra[0] if extra else None)))
        return
    require(not extra)
    if mode == "offer":
        require(config["visibility"] == "private")
        print(json.dumps(frame(config, mode, repository=config["repository"], base=config["base"])))
        return
    if mode in ("link", "revoke", "withdraw"):
        args = {"repository": config["repository"]} if mode == "link" else {}
        print(json.dumps(frame(config, mode, **args)))
        return
    if mode in ("issue", "issue-shared"):
        require(stat.S_ISSOCK(os.fstat(0).st_mode) and stat.S_ISSOCK(os.fstat(1).st_mode))
        request = sys.stdin.buffer.read(257)
        require(len(request) <= 256)
        key = Path(os.environ["CREDENTIALS_DIRECTORY"]) / "signing-key"
        print(json.dumps(issue(config, json.loads(request), key, shared=mode == "issue-shared")))
        return
    require(mode == "once")
    endpoint = Path("/run") / ("atomos-github-" + config["project"])
    folder = Path(os.environ["RUNTIME_DIRECTORY"])
    with (folder / "publisher.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        with tempfile.TemporaryDirectory(dir=folder) as tmp:
            root = Path(tmp)
            def connect():
                def issuer(request):
                    return channel(endpoint / "issuer.sock", request, timeout=40)
                return Publisher(root, *transport(config, root, issuer))
            result = deliver(config, lambda r: channel(endpoint / "catalog.sock", r), connect)
            print("Publication", result)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        sys.exit("Publication unavailable. Inspect the private service and task status.")
