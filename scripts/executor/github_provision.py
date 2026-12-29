"""Isolated, owner-invoked GitHub repository provisioning; no local Git.

This is the provisioner boundary, not the MCP catalog writer. The caller must
be the enrolled owner or a trusted service that has validated the exact intent.
The only external effect is POST /user/repos with private=True, auto_init=True.
"""
from __future__ import annotations

import argparse
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import sqlite3
import ssl
import stat
import sys
from dataclasses import dataclass

HOST = "api.github.com"
API_VERSION = "2026-03-10"
MAX_BODY = 262144
SLUG = re.compile(r"[a-z0-9](?:[a-z0-9-]{0,62}[a-z0-9])?")
REQUEST_ID = re.compile(r"[0-9a-f]{32}")
LOGIN = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?")
SHA = re.compile(r"[0-9a-f]{40}")


class Refused(Exception):
    """A bounded, non-secret refusal."""


def require(ok, reason="invalid"):
    if not ok:
        raise Refused(reason)


def duplicate_free(pairs):
    out = dict(pairs)
    require(len(out) == len(pairs))
    return out


def protected_file(path: Path, limit: int) -> bytes:
    """Only owner/root protected regular files; never follow a final symlink."""
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as f:
        st = os.fstat(f.fileno())
        require(stat.S_ISREG(st.st_mode) and st.st_nlink == 1
                and st.st_uid in (0, os.geteuid())
                and stat.S_IMODE(st.st_mode) in (0o400, 0o600)
                and 0 < st.st_size <= limit, "protected file required")
        raw = f.read(limit + 1)
        require(len(raw) == st.st_size, "protected file changed")
        return raw


@dataclass(frozen=True)
class Policy:
    owner_login: str
    owner_id: int
    enabled: bool

    def __post_init__(self):
        require(type(self.owner_login) is str and LOGIN.fullmatch(self.owner_login)
                and type(self.owner_id) is int and self.owner_id > 0
                and type(self.enabled) is bool, "invalid owner policy")

    @staticmethod
    def load(path):
        raw = protected_file(Path(path), 4096)
        value = json.loads(raw, object_pairs_hook=duplicate_free)
        require(type(value) is dict and set(value) == {"owner_login", "owner_id", "enabled"})
        return Policy(**value)


class GitHub:
    """Fixed HTTPS origin, bounded responses, no redirects or retry."""
    def __init__(self, token):
        require(type(token) is str and 1 <= len(token) <= 8192
                and all(33 <= ord(c) <= 126 for c in token), "invalid credential")
        self._token = token

    def request(self, method, path, body=None):
        # Routes constructed only by the provisioner, never supplied by a client.
        require(method in ("GET", "POST") and path.startswith("/") and "?" not in path)
        connection = http.client.HTTPSConnection(HOST, timeout=12,
                                                  context=ssl.create_default_context())
        try:
            headers = {"Accept": "application/vnd.github+json",
                       "Authorization": "Bearer " + self._token,
                       "X-GitHub-Api-Version": API_VERSION,
                       "User-Agent": "AtomOS-github-provision"}
            encoded = None
            if body is not None:
                encoded = json.dumps(body, separators=(",", ":")).encode()
                headers["Content-Type"] = "application/json"
            connection.request(method, path, body=encoded, headers=headers)
            response = connection.getresponse()
            raw = response.read(MAX_BODY + 1)
            require(len(raw) <= MAX_BODY, "response too large")
            # Ignore error bodies. They may include private data.
            if response.status not in (200, 201):
                return response.status, None
            data = json.loads(raw, object_pairs_hook=duplicate_free)
            require(type(data) is (list if path == "/app/installations" else dict), "invalid response")
            return response.status, data
        finally:
            connection.close()


class Ledger:
    """Private durable metadata only; no checkout, Git objects or credentials."""
    def __init__(self, root):
        root = Path(root).absolute()
        st = root.lstat()
        require(root.resolve() == root and stat.S_ISDIR(st.st_mode)
                and st.st_uid == os.geteuid() and stat.S_IMODE(st.st_mode) == 0o700,
                "private state directory required")
        path = root / "repository-provision.db"
        fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
        try:
            m = os.fstat(fd)
            require(stat.S_ISREG(m.st_mode) and m.st_nlink == 1
                    and m.st_uid == os.geteuid() and stat.S_IMODE(m.st_mode) == 0o600,
                    "private state file required")
        finally:
            os.close(fd)
        self.db = sqlite3.connect(path, timeout=10, isolation_level=None)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA trusted_schema=OFF")
        self.db.execute("PRAGMA synchronous=FULL")
        self.db.execute("PRAGMA journal_mode=DELETE")
        self.db.execute("""CREATE TABLE IF NOT EXISTS requests(
            request_id TEXT PRIMARY KEY,
            owner_id INTEGER NOT NULL, owner_login TEXT NOT NULL,
            slug TEXT NOT NULL COLLATE NOCASE,
            marker TEXT NOT NULL,
            state TEXT NOT NULL,
            attempted INTEGER NOT NULL DEFAULT 0,
            repository_id INTEGER, tip TEXT,
            reason TEXT,
            UNIQUE(owner_id, slug)
        ) STRICT""")

    def close(self):
        self.db.close()

    def row(self, request_id):
        require(type(request_id) is str and REQUEST_ID.fullmatch(request_id))
        return self.db.execute("SELECT * FROM requests WHERE request_id=?", (request_id,)).fetchone()

    def receipt(self, request_id):
        row = self.row(request_id)
        if row is None:
            return {"state": "missing", "request_id": request_id}
        result = {"state": row["state"], "request_id": request_id,
                  "repository": row["owner_login"] + "/" + row["slug"],
                  "attempted": bool(row["attempted"])}
        if row["state"] == "verified":
            result.update(repository_id=row["repository_id"], default_branch="main",
                          tip=row["tip"], visibility="private")
        if row["reason"]:
            result["reason"] = row["reason"]
        return result

    def reserve(self, policy, request_id, slug):
        require(type(slug) is str and SLUG.fullmatch(slug), "invalid repository slug")
        require(type(request_id) is str and REQUEST_ID.fullmatch(request_id))
        marker = "AtomOS creation " + hashlib.sha256(
            f"atomos-github-provision-v1\n{policy.owner_id}\n{slug}\n{request_id}".encode()
        ).hexdigest()
        self.db.execute("BEGIN IMMEDIATE")
        try:
            row = self.row(request_id)
            if row:
                require((row["owner_id"], row["owner_login"], row["slug"], row["marker"])
                        == (policy.owner_id, policy.owner_login, slug, marker),
                        "request ID already bound to a different intent")
                self.db.commit()
                return False
            require(self.db.execute("SELECT count(*) FROM requests").fetchone()[0] < 256,
                    "provisioning ledger limit")
            try:
                self.db.execute(
                    "INSERT INTO requests(request_id,owner_id,owner_login,slug,marker,state) "
                    "VALUES(?,?,?,?,?,'prepared')",
                    (request_id, policy.owner_id, policy.owner_login, slug, marker))
            except sqlite3.IntegrityError:
                raise Refused("repository name already reserved") from None
            self.db.commit()
            return True
        except BaseException:
            self.db.rollback()
            raise

    def claim(self, request_id):
        require(self.db.execute("UPDATE requests SET state='sending', attempted=1 "
                                "WHERE request_id=? AND state='prepared' AND attempted=0",
                                (request_id,)).rowcount == 1, "creation already claimed")

    def pin_response(self, request_id, repository_id):
        require(type(repository_id) is int and repository_id > 0)
        require(self.db.execute("UPDATE requests SET repository_id=? "
                                "WHERE request_id=? AND attempted=1 AND "
                                "(repository_id IS NULL OR repository_id=?)",
                                (repository_id, request_id, repository_id)).rowcount == 1,
                "repository response identity conflict")

    def settle(self, request_id, state, reason=None, repository_id=None, tip=None):
        require(state in ("blocked", "conflict", "unknown", "verified"))
        # Do not regress a verified receipt if a concurrent readback completes.
        self.db.execute(
            "UPDATE requests SET state=?, reason=?, repository_id=COALESCE(?,repository_id), tip=COALESCE(?,tip) "
            "WHERE request_id=? AND state<>'verified'",
            (state, reason, repository_id, tip, request_id))


class Provisioner:
    def __init__(self, policy, ledger, api):
        self.policy, self.ledger, self.api = policy, ledger, api

    def _identity(self):
        status, account = self.api.request("GET", "/user")
        require(status == 200 and type(account) is dict
                and type(account.get("id")) is int and account.get("id") == self.policy.owner_id
                and account.get("login") == self.policy.owner_login,
                "authenticated owner mismatch")

    def _path(self, row):
        return "/repos/" + row["owner_login"] + "/" + row["slug"]

    def _bound(self, row):
        require(row is not None and (row["owner_id"], row["owner_login"]) ==
                (self.policy.owner_id, self.policy.owner_login), "owner binding mismatch")

    def _verify_repo(self, row, repo, expected_id=None):
        require(type(repo) is dict and type(repo.get("id")) is int and repo["id"] > 0,
                "repository identity missing")
        require(expected_id is None or repo["id"] == expected_id, "repository ID mismatch")
        require(repo.get("full_name") == row["owner_login"] + "/" + row["slug"]
                and type(repo.get("owner")) is dict
                and type(repo["owner"].get("id")) is int
                and repo["owner"].get("id") == row["owner_id"]
                and repo["owner"].get("login") == row["owner_login"]
                and repo.get("private") is True and repo.get("visibility") == "private"
                and repo.get("description") == row["marker"]
                and repo.get("default_branch") == "main",
                "repository identity, visibility, marker or default branch mismatch")
        return repo["id"]

    def _readback(self, row, expected_id=None):
        status, repo = self.api.request("GET", self._path(row))
        require(status == 200, "repository readback unavailable")
        repo_id = self._verify_repo(row, repo, expected_id if expected_id is not None else row["repository_id"])
        self.ledger.pin_response(row["request_id"], repo_id)
        status, ref = self.api.request("GET", self._path(row) + "/git/ref/heads/main")
        require(status == 200 and type(ref) is dict and ref.get("ref") == "refs/heads/main"
                and type(ref.get("object")) is dict
                and ref["object"].get("type") == "commit"
                and type(ref["object"].get("sha")) is str
                and SHA.fullmatch(ref["object"]["sha"]), "main branch not verified")
        # Check identity again after the branch read. Do not allow a rename,
        # visibility change or same-name replacement between the observations.
        status, repo = self.api.request("GET", self._path(row))
        require(status == 200 and self._verify_repo(row, repo, repo_id) == repo_id,
                "repository changed during readback")
        self.ledger.settle(row["request_id"], "verified", repository_id=repo_id,
                           tip=ref["object"]["sha"])

    def create(self, request_id, slug, *, permit=None):
        require(self.policy.enabled, "creation disabled")
        if not self.ledger.reserve(self.policy, request_id, slug):
            return self.ledger.receipt(request_id)
        row = self.ledger.row(request_id)
        try:
            self._identity()
            # A 404 may be absence or invisibility. POST still cannot adopt a
            # collision; only our claimed creation may later be reconciled.
            status, _ = self.api.request("GET", self._path(row))
            if status == 200:
                self.ledger.settle(request_id, "conflict", "name already exists")
                return self.ledger.receipt(request_id)
            require(status == 404, "name preflight unavailable")
        except Exception:
            self.ledger.settle(request_id, "blocked", "owner or name preflight failed")
            return self.ledger.receipt(request_id)
        self.ledger.claim(request_id)
        try:
            if permit is not None:
                permit()
            status, response = self.api.request("POST", "/user/repos", {
                "name": slug, "private": True, "auto_init": True,
                "description": row["marker"]})
            if status in (401, 403, 404, 409, 422):
                self.ledger.settle(request_id, "conflict" if status in (409, 422) else "blocked",
                                   "creation refused")
            else:
                require(status == 201, "creation outcome uncertain")
                self.ledger.pin_response(request_id, response["id"])
                repo_id = self._verify_repo(row, response)
                self._readback(row, repo_id)
        except Exception:
            self.ledger.settle(request_id, "unknown", "readback required; do not resend")
        return self.ledger.receipt(request_id)

    def reconcile(self, request_id):
        row = self.ledger.row(request_id)
        self._bound(row)
        # Reconcile only after the durable POST claim. Never adopt a name
        # collision or retry any mutation.
        require(row["attempted"] and row["state"] in ("sending", "unknown", "verified"),
                "request is not eligible for readback")
        if row["state"] == "verified":
            return self.ledger.receipt(request_id)
        try:
            self._identity()
            self._readback(row)
        except Exception:
            self.ledger.settle(request_id, "unknown", "readback not verified")
        return self.ledger.receipt(request_id)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--policy", required=True, type=Path)
    parser.add_argument("--state", required=True, type=Path)
    parser.add_argument("--credential", type=Path)
    parser.add_argument("operation", choices=("status", "create", "reconcile"))
    parser.add_argument("request_id")
    parser.add_argument("slug", nargs="?")
    args = parser.parse_args()
    ledger = None
    try:
        policy = Policy.load(args.policy)
        require((args.operation == "create") == (args.slug is not None))
        ledger = Ledger(args.state)
        if args.operation == "status":
            row = ledger.row(args.request_id)
            require(row is None or (row["owner_id"], row["owner_login"]) ==
                    (policy.owner_id, policy.owner_login), "owner binding mismatch")
            result = ledger.receipt(args.request_id)
        else:
            require(args.credential is not None, "separate credential required")
            token = protected_file(args.credential, 4096).decode("ascii").strip()
            provision = Provisioner(policy, ledger, GitHub(token))
            result = (provision.create(args.request_id, args.slug)
                      if args.operation == "create" else provision.reconcile(args.request_id))
        print(json.dumps(result, separators=(",", ":")))
        return 0
    except Exception:
        # Never log a provider body, credential, filesystem path or raw error.
        print('{"state":"refused"}')
        return 1
    finally:
        if ledger is not None:
            ledger.close()


if __name__ == "__main__":
    sys.exit(main())
