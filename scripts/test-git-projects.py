"""Exercise the real one-request Git catalog with disposable repositories only."""
from contextlib import closing
import fcntl
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import unittest

BIN = Path(os.environ["ATOMOS_PROJECTS_BIN"]).resolve(strict=True)
KEY = "1" * 32
CREATE = dict(op="create", key=KEY, name="Sample")
ENV = {"GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",
       "GIT_ALLOW_PROTOCOL": "", "GIT_TERMINAL_PROMPT": "0"}


def git(cwd, *args):
    return subprocess.run(["/usr/bin/git", *args], cwd=cwd, env=ENV, check=True,
                          capture_output=True, timeout=5, text=True).stdout.strip()


class Catalog(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.root = self.base / "catalog"
        self.root.mkdir(mode=0o700)
        self.db = self.root / "projects.db"
        self.assertEqual(self.request(op="init"), {"state": "initialized"})

    def request(self, ok=True, **kwargs):
        result = subprocess.run([BIN], cwd=self.root, input=json.dumps(kwargs).encode(),
                                capture_output=True, timeout=18)
        self.assertNotIn(os.fsencode(self.base), result.stdout + result.stderr)
        if not ok:
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, b"")
            self.assertEqual(result.stderr, b"project catalog request refused or incomplete\n")
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def sql(self, statement):
        with closing(sqlite3.connect(self.db)) as db, db:
            return db.execute(statement).fetchall()

    def repo(self, name="external", bare=False):
        path = self.base / name
        git(self.base, "init", "--quiet", "--template=", "--initial-branch=main",
            *(["--bare"] if bare else []), name)
        return path

    def test_create_and_lost_reply(self):
        first = self.request(**CREATE)
        self.assertEqual(first["state"], "verified")
        project = self.root / first["id"]
        readme = (project / "README.md").read_text()
        self.assertIn("Sample", readme)
        self.assertIn("OpenSpec", readme)
        work = project / "checkout"
        origin = project / "origin.git"
        self.assertEqual(git(work, "rev-parse", "--show-toplevel"), str(work))
        self.assertEqual(git(work, "remote", "get-url", "origin"), str(origin))
        self.assertEqual(git(origin, "rev-parse", "--is-bare-repository"), "true")
        self.assertEqual(git(work, "status", "--porcelain"), "")
        self.assertEqual(self.request(op="status", key=KEY), first)
        self.assertEqual(self.request(**CREATE), first)
        self.request(False, **dict(CREATE, name="Other"))
        self.assertEqual(self.sql("SELECT * FROM history"), [(first["id"], 1, "project_created")])
        self.assertEqual(self.request(op="list")["items"], [{"id": first["id"], "name": "Sample"}])

    def test_branch_and_project_name_are_not_identity(self):
        work = self.repo()
        (work / "file").write_text("sample")
        git(work, "add", "file")
        git(work, "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
            "commit", "-qm", "sample")
        bind = dict(CREATE, op="bind", checkout=str(work))
        project = self.request(**bind)
        self.assertFalse(project["local_origin"])
        git(work, "switch", "-c", "feature/topic")
        self.assertEqual(self.request(op="open", id=project["id"]), project)
        rename = dict(op="rename", id=project["id"], revision=1, name="Renamed")
        new = self.request(**rename)
        self.assertEqual(new, dict(project, name="Renamed", revision=2))
        self.request(False, **rename)
        self.assertEqual(self.request(**bind), new)
        self.request(False, **dict(bind, key="2" * 32))
        self.assertEqual(git(work, "status", "--porcelain"), "")

    def test_missing_and_invalid_never_activate(self):
        legacy = self.base / "legacy"
        legacy.mkdir()
        note = legacy / "notes"
        note.write_text("untouched")
        for path in [legacy, self.base / "missing", self.repo("bare", True)]:
            self.request(False, **dict(CREATE, op="bind", checkout=str(path)))
        self.assertEqual(note.read_text(), "untouched")
        self.assertEqual(list(legacy.iterdir()), [note])
        self.assertEqual(self.request(op="status", key=KEY), {"state": "missing"})
        self.assertEqual(self.sql("SELECT count(*) FROM project"), [(0,)])
        self.assertEqual(self.sql("SELECT count(*) FROM history"), [(0,)])

    def test_same_path_and_copied_git_directory_are_not_identity(self):
        work = self.repo()
        first = self.request(**dict(CREATE, op="bind", checkout=str(work)))
        old = self.base / "old"
        work.rename(old)
        self.request(False, op="open", id=first["id"])
        work.symlink_to(old, target_is_directory=True)
        self.request(False, op="open", id=first["id"])
        work.unlink()
        shutil.copytree(old, work)
        self.request(False, op="status", key=KEY)
        self.request(False, op="rename", id=first["id"], revision=1, name="New")
        self.assertEqual(self.request(op="list")["state"], "unverified_index")

    def test_origin_requires_explicit_exact_local_bare_identity(self):
        work = self.repo()
        bare = self.repo("origin.git", True)
        other = self.repo("other.git", True)
        git(work, "remote", "add", "origin", str(bare))
        bind = dict(CREATE, op="bind", checkout=str(work))
        self.request(False, **bind)
        self.request(False, **bind, origin=str(other))
        project = self.request(**bind, origin=str(bare))
        for dest in [str(other), "https://other.invalid/replacement"]:
            git(work, "remote", "set-url", "origin", dest)
            self.request(False, op="open", id=project["id"])
        git(work, "remote", "set-url", "origin", str(bare))
        self.assertEqual(self.request(op="open", id=project["id"]), project)
        bare.rename(self.base / "moved")
        self.repo("origin.git", True)
        self.request(False, **bind, origin=str(bare))

    def test_reject_indirection_without_executing_it(self):
        work = self.repo()
        project = self.request(**dict(CREATE, op="bind", checkout=str(work)))
        config = work / ".git/config"
        original = config.read_text()
        for extra in ['[include]\n path = /dev/null', '[core]\n worktree = ..',
                      '[remote "origin"]\n pushurl = https://other.invalid/path',
                      '[url "https://other.invalid"]\n insteadOf = local:']:
            config.write_text(original + extra + "\n")
            self.request(False, op="open", id=project["id"])
        config.write_text(original)
        (work / ".git/objects/info/alternates").write_text(str(self.base))
        self.request(False, op="open", id=project["id"])

    def test_lost_origin_checkpoint_reuses_bare_repository(self):
        self.sql("CREATE TRIGGER pause BEFORE UPDATE OF origin_pin ON project "
                 "BEGIN SELECT RAISE(ABORT,'pause'); END")
        self.request(False, **CREATE)
        [(project,)] = self.sql("SELECT id FROM project WHERE stage IS NOT NULL AND origin_pin IS NULL")
        root = self.root / project
        bare = root / "origin.git"
        self.assertEqual(git(bare, "rev-parse", "--is-bare-repository"), "true")
        self.assertEqual(list((root / "checkout/.git").iterdir()), [])
        stamp = (bare / "config").stat().st_mtime_ns
        self.assertEqual(self.request(op="list")["items"], [])
        self.sql("DROP TRIGGER pause")
        self.assertEqual(self.request(**CREATE)["id"], project)
        self.assertEqual((bare / "config").stat().st_mtime_ns, stamp)
        self.assertEqual(len(self.sql("SELECT * FROM history")), 1)

    def test_missing_binding_is_not_recreated(self):
        project = self.request(**CREATE)
        checkout = self.root / project["id"] / "checkout"
        (checkout / ".git").rename(checkout / "moved")
        self.request(False, **CREATE)
        self.assertFalse((checkout / ".git").exists())
        self.assertEqual(self.sql("SELECT count(*) FROM history"), [(1,)])

    def test_catalog_scope_and_private_storage(self):
        self.assertEqual(self.db.stat().st_mode & 0o777, 0o600)
        old = self.root
        self.root = self.base / "copy"
        shutil.copytree(old, self.root)
        self.request(False, op="list")
        self.root = old
        self.root.chmod(0o755)
        self.request(False, **CREATE)
        self.root.chmod(0o700)
        self.assertEqual(self.sql("SELECT count(*) FROM project"), [(0,)])

    def test_catalog_cap_includes_pending_projects(self):
        self.sql("CREATE TRIGGER pause BEFORE UPDATE OF stage ON project "
                 "BEGIN SELECT RAISE(ABORT,'pause'); END")
        for i in range(32):
            self.request(False, **dict(CREATE, key=f"{i:032x}"))
        self.sql("DROP TRIGGER pause")
        self.request(False, **CREATE)
        self.assertEqual(self.sql("SELECT count(*) FROM project"), [(32,)])
        self.assertEqual(self.request(op="list")["items"], [])

    def interrupt(self):
        # Fail the activation transaction after both repositories are durable.
        self.sql("CREATE TRIGGER pause BEFORE INSERT ON history BEGIN SELECT RAISE(ABORT,'pause'); END")
        self.request(False, **CREATE)
        self.assertEqual(self.request(op="status", key=KEY), {"state": "pending"})
        self.assertEqual(self.request(op="list")["items"], [])
        self.assertEqual(self.sql("SELECT count(*) FROM history"), [(0,)])
        [(project,)] = self.sql("SELECT id FROM project WHERE binding IS NULL AND candidate IS NOT NULL")
        self.request(False, op="open", id=project)
        self.sql("DROP TRIGGER pause")
        return self.root / project

    def test_recovery_publishes_once_without_reinitializing(self):
        project = self.interrupt()
        files = [project / "origin.git/config", project / "checkout/.git/config"]
        before = [p.stat().st_mtime_ns for p in files]
        self.request(False, **dict(CREATE, name="Conflict"))
        self.assertEqual(self.request(**CREATE)["id"], project.name)
        self.assertEqual([p.stat().st_mtime_ns for p in files], before)
        self.assertEqual(self.sql("SELECT * FROM history"), [(project.name, 1, "project_created")])

    def test_recovery_refuses_substituted_partial_effect(self):
        project = self.interrupt()
        origin = project / "origin.git"
        saved = project / "saved"
        origin.rename(saved)
        shutil.copytree(saved, origin)
        self.request(False, **CREATE)
        self.assertEqual(self.request(op="status", key=KEY), {"state": "pending"})
        self.assertEqual(self.sql("SELECT count(*) FROM history"), [(0,)])

    def test_busy_catalog_and_invalid_requests(self):
        self.request(False, op="init")
        for fields in [dict(key="bad"), dict(name=""), dict(name="x"*65),
                       dict(remote="other"), dict(name="a"*4096)]:
            self.request(False, **dict(CREATE, **fields))
        fd = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
            self.request(False, **CREATE)
        finally:
            os.close(fd)
        self.assertEqual(self.request(op="list")["items"], [])


if __name__ == "__main__":
    unittest.main()
