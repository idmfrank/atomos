"""Exercise owner review against disposable repositories with no live project."""
from pathlib import Path
import json
import runpy
import subprocess
import unittest

HERE = Path(__file__).resolve().parent
helpers = runpy.run_path(str(HERE / "test-project-history.py"))
token = helpers["token"]
CLI = HERE.parent / "tools/openspec/bin/openspec"
DRAFT = json.loads((HERE.parent / "crates/atomos-spec/fixtures/draft.json").read_text())
NAME = "add-reading-group"
PATH = "openspec/changes/" + NAME


class Changes(unittest.TestCase):
    command = helpers["History"].command
    call = helpers["History"].call
    post = helpers["History"].post
    cursor = helpers["History"].cursor
    sql = helpers["History"].sql

    def git(self, *args):
        return subprocess.check_output(
            ["/usr/bin/git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
             "-c", "core.hooksPath=/dev/null", *args], cwd=self.checkout, timeout=10,
            env={"GIT_CONFIG_NOSYSTEM":"1", "GIT_CONFIG_GLOBAL":"/dev/null",
                 "GIT_ALLOW_PROTOCOL":""}, text=True).strip()

    def setUp(self):
        helpers["History"].setUp(self)
        self.checkout = self.root / self.project / "checkout"
        self.dest = self.checkout / PATH
        self.git("commit", "-q", "--allow-empty", "-m", "base")
        self.base = self.git("rev-parse", "HEAD")
        self.post(1, "Private conversation about meeting access")
        self.act("get", ok=False)
        self.assertEqual(self.command(op="enable_changes")["state"], "changes_enabled")

    def act(self, kind, ok=True, project=None, change=None, **fields):
        return self.command(ok, op="change", id=project or self.project, change=change or token(10),
                            action=dict(kind=kind, **fields))

    def save(self, **kw):
        return self.act("save", **dict(dict(expected=0, source=self.cursor(2),
                                            source_revision=1, draft=DRAFT), **kw))

    def approve(self):
        self.save()
        review = self.act("review")
        self.assertNotIn("publication", review)
        self.act("decide", target=review["target"], approve=True)
        return self.act("review")["publication"]

    def test_round_trip_and_separate_evidence(self):
        proof = self.approve()
        review = self.act("review")
        self.assertEqual(review["record"]["draft"], DRAFT)
        self.assertEqual(review["commit"], self.base)
        self.assertEqual(review["directory"], PATH)
        self.assertFalse(self.dest.exists())
        self.act("publish", publication=review["target"], ok=False)
        self.assertFalse(self.dest.exists())
        result = self.act("publish", publication=proof)
        self.assertEqual(result["state"], "files_match")
        self.assertFalse(result["tasks_verified"])
        self.assertEqual(result["task_file"], PATH+"/tasks.md")
        self.assertEqual(self.act("publish", publication=proof), result)
        self.assertEqual(self.act("verify"), result)
        files = {str(p.relative_to(self.dest)):p.read_text() for p in self.dest.rglob("*") if p.is_file()}
        self.assertEqual(set(files), {"proposal.md", "tasks.md", "design.md", "specs/reading-group/spec.md"})
        self.assertEqual(files, review["files"])
        for private in [DRAFT["objective"], DRAFT["constraint"], self.project, "Private conversation", proof]:
            self.assertNotIn(private, str(files))
        for name in ("requirement", "when", "then"):
            self.assertIn(DRAFT[name], files["specs/reading-group/spec.md"])
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.git("ls-files"), "")
        self.assertEqual(self.call("page")["events"][-1]["kind"], "change_published")
        self.assertEqual(len(self.call("page")["events"]), 6)
        # Use the trusted launcher, never code from a bound project.
        self.assertEqual(subprocess.check_output([CLI, "--version"], text=True, timeout=15).strip(), "2.4.1")
        subprocess.run([CLI, "validate", NAME, "--strict", "--no-interactive"],
                       check=True, cwd=self.checkout, timeout=25)
        status = json.loads(subprocess.check_output([CLI, "status", "--change", NAME, "--json"],
                                                   cwd=self.checkout, timeout=25))
        self.assertTrue(status["isComplete"])
        self.assertEqual(len(status["artifacts"]), 4)
        self.git("add", "--", PATH)
        self.git("commit", "-q", "-m", "local fixture")
        self.assertNotEqual(self.act("verify")["current_commit"], self.base)
        (self.dest / "tasks.md").write_text("changed")
        self.act("verify", ok=False)
        self.act("publish", publication=proof, ok=False)
        self.assertEqual((self.dest / "tasks.md").read_text(), "changed")

    def test_stale_revision_and_rejection(self):
        self.save()
        earlier = self.act("review")
        self.save(ok=False)
        self.save(expected=1, draft=dict(DRAFT, objective="Private revised goal."))
        self.act("decide", target=earlier["target"], approve=True, ok=False)
        target = self.act("review")["target"]
        self.act("decide", target=target, approve=False)
        self.act("decide", target=target, approve=True, ok=False)
        self.act("publish", publication=target, ok=False)
        self.assertFalse(self.dest.exists())

    def test_changed_commit_and_branch(self):
        proof = self.approve()
        self.git("switch", "-q", "-c", "other")
        self.act("publish", publication=proof, ok=False)
        self.git("switch", "-q", "main")
        self.git("commit", "-q", "--allow-empty", "-m", "new base")
        self.assertNotIn("publication", self.act("review"))
        self.act("publish", publication=proof, ok=False)
        self.assertFalse(self.dest.exists())

    def test_edited_draft_invalidates_publication(self):
        proof = self.approve()
        self.save(expected=1, draft=dict(DRAFT, constraint="Other private constraint."))
        self.assertFalse(self.act("review")["approval_current"])
        self.act("publish", publication=proof, ok=False)
        self.assertFalse(self.dest.exists())

    def test_existing_destination_and_main_spec(self):
        proof = self.approve()
        self.dest.mkdir(parents=True)
        self.act("publish", publication=proof, ok=False)
        self.dest.rmdir()
        cap = self.checkout / "openspec/specs/reading-group"
        cap.mkdir(parents=True)
        self.act("publish", publication=proof, ok=False)
        self.assertFalse(self.dest.exists())

    def test_tracked_but_deleted_target(self):
        self.dest.mkdir(parents=True)
        p = self.dest / "proposal.md"
        p.write_text("protected")
        self.git("add", "--", PATH)
        self.git("commit", "-q", "-m", "existing")
        p.unlink()
        self.dest.rmdir()
        self.save()
        self.act("review", ok=False)

    def test_no_alias(self):
        proof = self.approve()
        outside = self.root.parent / "outside"
        outside.mkdir()
        (self.checkout / "openspec").symlink_to(outside)
        self.act("publish", publication=proof, ok=False)
        self.assertEqual(list(outside.iterdir()), [])

    def test_project_and_source_scope(self):
        other = self.command(op="create", key=token(4), name="Other")["id"]
        self.post(5, "another", project=other)
        self.save(project=other, ok=False)
        self.save(source=self.cursor(1), ok=False)
        proof = self.approve()
        self.act("publish", project=other, publication=proof, ok=False)
        self.assertEqual(self.act("get", project=other)["state"], "missing")
        self.call("correct", target=self.cursor(2), revision=1, key=token(23), text="different")
        self.assertIsNone(self.act("get")["draft"])
        self.act("publish", publication=proof, ok=False)
        self.assertNotIn(DRAFT["constraint"].encode(), self.db.read_bytes())
        self.assertFalse(self.dest.exists())

    def test_unrecognized_fields_and_markup(self):
        for change in ({"source":"private"}, {"key":"../elsewhere"}, {"tasks":["run"]},
                       {"then":"OK\n## REMOVED Requirements"}, {"when":"https://example.invalid"}):
            self.save(draft=dict(DRAFT, **change), ok=False)
        self.save(execute=True, ok=False)
        self.assertEqual(self.act("get")["state"], "missing")

    def interrupt(self):
        proof = self.approve()
        self.sql("CREATE TRIGGER stop BEFORE INSERT ON history WHEN new.kind='change_published' "
                 "BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.act("publish", publication=proof, ok=False)
        self.assertEqual(self.act("get")["state"], "pending")
        self.assertTrue(self.dest.is_dir())
        self.sql("DROP TRIGGER stop")
        return proof

    def test_recover_missing_ack_without_repeating_effect(self):
        proof = self.interrupt()
        self.assertEqual(self.act("review")["publication"], proof)
        old = self.dest.stat().st_ino
        self.assertEqual(self.act("publish", publication=proof)["state"], "files_match")
        self.assertEqual(self.dest.stat().st_ino, old)
        kinds = [e["kind"] for e in self.call("page")["events"]]
        self.assertEqual(kinds.count("change_published"), 1)
        self.assertEqual(kinds.count("change_pending"), 1)
        self.assertEqual(list(self.root.glob(".change-*")), [])

    def test_substituted_directory_after_interruption(self):
        import shutil
        proof = self.interrupt()
        prev = self.dest.with_name("previous")
        self.dest.rename(prev)
        shutil.copytree(prev, self.dest)
        self.act("publish", publication=proof, ok=False)
        self.assertEqual(self.act("get")["state"], "pending")

    def test_extra_file_and_link_break_verification(self):
        self.act("publish", publication=self.approve())
        extra = self.dest / "other"
        extra.write_text("extra")
        self.act("verify", ok=False)
        extra.unlink()
        (self.root.parent / "alias").hardlink_to(self.dest / "tasks.md")
        self.act("verify", ok=False)

    def test_forgetting_source_preserves_published_files(self):
        self.act("publish", publication=self.approve())
        self.call("forget", target=self.cursor(2), revision=1, key=token(23))
        self.assertEqual(self.act("get")["state"], "withdrawn")
        self.assertTrue((self.dest / "proposal.md").is_file())
        self.act("review", ok=False)

    def test_unborn_branch_supports_drafting_only(self):
        other = self.command(op="create", key=token(94), name="New")["id"]
        src = self.post(7, "Create a new feature", project=other)["cursor"]
        self.save(project=other, source=src)
        self.act("review", project=other, ok=False)
        self.assertEqual(self.act("get", project=other)["state"], "draft")

    def test_optional_replay_cannot_supply_owner_source(self):
        self.command(op="enable_replay")
        self.assertEqual(self.command(op="enable_changes")["state"], "changes_enabled")
        sel = dict(key=token(70), source=self.cursor(2), revision=1, route="substitute")

        def replay(**action):
            return self.command(op="replay", id=self.project, action=action)

        proof = replay(kind="review", selection=sel)["review"]
        replay(kind="begin", selection=sel, review=proof, access="eligible")
        replay(kind="finish", key=token(70), outcome="complete")
        reply = self.call("page")["events"][-1]
        self.assertEqual(reply["actor"], "provider")
        self.save(source=reply["cursor"], ok=False)
        self.assertEqual(self.save()["state"], "draft")


if __name__ == "__main__":
    unittest.main()
