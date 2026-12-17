"""Stopped, synthetic projects only. REFERENCE is the frozen earlier release."""
from contextlib import ExitStack
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess as sp
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from managed_scratch import scratch

BIN = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)
REFERENCE = Path(os.environ["ATOMOS_PROJECT_REFERENCE"]).resolve(strict=True)


class ProjectFixture(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.tmp = stack.enter_context(scratch())
        self.launch, self.root, self.backup = (self.tmp / x for x in ("launch", "projects", "backup"))
        for path in self.launch, self.root, self.backup:
            path.mkdir(mode=0o700)
        self.project = self.root / "alpha"
        self.db = self.project / "memory.db"
        self.scope = self.old("create")["scope"]
        self.selection = self.launch / "selection.json"
        self.select(self.root, self.scope)
        self.active = self.tmp / "active"
        self.active.symlink_to(BIN)

    def select(self, root, scope):
        self.selection.write_text(json.dumps(dict(project="alpha", scope=scope, root=str(root))))
        self.selection.chmod(0o600)

    def invoke(self, *args, data=None, ok=True, binary=None, cwd=None):
        frame = json.dumps(data).encode() if data is not None else b""
        result = sp.run([binary or self.active, *args], cwd=cwd or self.launch, input=frame,
                        capture_output=True, timeout=10)
        if not ok:
            self.assertEqual((result.returncode, result.stdout, result.stderr),
                             (1, b"", b"project request refused or incomplete\n"))
            return
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        self.assertLessEqual(len(result.stdout), 4096)
        return json.loads(result.stdout)

    def old(self, op, **kwargs):
        if op not in ("create", "open"):
            kwargs["scope"] = self.scope
        return self.invoke(binary=REFERENCE, cwd=self.root, data=dict(op=op, project="alpha", **kwargs))

    def ask(self, op, ok=True, **kwargs):
        return self.invoke("--selected", ok=ok, data=dict(project="alpha", scope=self.scope,
                                                        action=dict(op=op, **kwargs)))

    def export(self):
        result = self.invoke("--backup", self.backup)
        self.assertEqual(result["sha256"], hashlib.sha256((self.backup / "project.amg").read_bytes()).hexdigest())
        return result["sha256"]

    def draft(self, **values):
        doc = dict(key="reading-group", objective="Include remote participants",
                   constraint="Keep contact details private", requirement="add a remote option",
                   when="a member cannot attend", then="the agenda lists a remote option")
        return dict(doc, **values)

    def save(self, generation, revision=None, ok=True, source="Owner note", **values):
        return self.ask("save", generation=generation, revision=revision, draft=self.draft(**values),
                        ok=ok, source=source)

    def review(self, key="reading-group", ok=True):
        return self.ask("review", key=key, ok=ok)

    def decision(self, show, **changes):
        action = dict(op="decide", key=show["document"]["draft"]["key"],
                      generation=show["generation"], revision=show["revision"],
                      target=show["target"], decision="approve", reason="Matches the agreed scope")
        return dict(project="alpha", scope=self.scope, action=dict(action, **changes))

    def decide(self, show, ok=True, **changes):
        return self.invoke("--record-review", data=self.decision(show, **changes), ok=ok)

    def work(self, generation, key="invite", description="Invite members"):
        return self.old("records", action=dict(op="add_work", key=key, generation=generation,
                                               description=description, source="Private work source"))


class Projects(ProjectFixture):
    def test_release_switch_and_restore(self):
        self.old("remember", generation=0, key="goal", text="check the report")
        self.old("records", action=dict(op="add_work", key="inspect", generation=1,
                                       description="read the report", source="review"))
        self.old("records", action=dict(op="save_handoff", generation=2,
                                       selection=dict(decisions=[], work=[2], next=2)))
        handoff = self.old("records", action=dict(op="handoff"))
        status = dict(project="alpha", generation=3)
        self.assertEqual(self.ask("status"), status)
        self.active.unlink()
        self.active.symlink_to(REFERENCE)
        self.assertEqual(self.invoke(cwd=self.root, data=dict(op="open", project="alpha"))["scope"], self.scope)
        self.ask("status", ok=False)
        self.active.unlink()
        self.active.symlink_to(BIN)
        self.assertEqual(self.ask("status"), status)
        sha = self.export()
        self.invoke("--backup", self.backup, ok=False)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.project.rename(self.tmp / "stopped")
        self.ask("status", ok=False)
        self.assertEqual(self.invoke("--restore", self.backup, sha), dict(restored=True, generation=3))
        self.assertEqual(self.old("records", action=dict(op="handoff")), handoff)
        self.assertEqual(self.old("recall", key="goal")["text"], "check the report")
        self.assertEqual(self.ask("status"), status)

    def test_interrupted_or_wrong_backup(self):
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        stage = self.backup / "restore-stage"
        stage.mkdir(mode=0o700)
        (stage / "memory.db").write_bytes(b"interrupted")
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse(self.project.exists())
        self.assertEqual((stage / "memory.db").read_bytes(), b"interrupted")
        stage.rename(self.tmp / "interrupted")
        self.invoke("--restore", self.backup, "0"*64, ok=False)
        file = self.backup / "project.amg"
        file.write_bytes(file.read_bytes()[:-8])
        self.invoke("--restore", self.backup, sha, ok=False)
        self.invoke("--restore", self.backup, hashlib.sha256(file.read_bytes()).hexdigest(), ok=False)
        self.assertFalse(self.project.exists())

    def test_selection_and_wrong_root(self):
        sha = self.export()
        before = self.db.read_bytes()
        other = self.tmp / "other"
        other.mkdir(mode=0o700)
        self.select(other, self.scope)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse((other / "alpha").exists())
        shutil.copytree(self.project, other / "alpha")
        self.ask("status", ok=False)
        self.select(self.root, "a"*64)
        self.ask("status", ok=False)
        self.select(self.root, self.scope)
        self.selection.chmod(0o644)
        self.ask("status", ok=False)
        self.selection.chmod(0o600)
        fd = os.open(self.root, os.O_DIRECTORY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
            self.ask("status", ok=False)
        finally:
            os.close(fd)
        self.assertEqual(self.db.read_bytes(), before)

    def test_revisions_and_binary_rollback(self):
        self.assertEqual(self.ask("list"), dict(generation=0, items={}))
        self.assertEqual(self.save(0)["revision"], 1)
        self.active.unlink()
        self.active.symlink_to(REFERENCE)
        self.assertEqual(self.invoke(cwd=self.root, data=dict(op="index", project="alpha",
                                                             scope=self.scope)), dict(generation=1, notes={}))
        self.old("remember", key="reading-group", text="separate", generation=1)
        self.active.unlink()
        self.active.symlink_to(BIN)
        self.save(1, 1, ok=False)
        self.save(2, ok=False)
        self.ask("forget", generation=1, revision=1, key="reading-group", ok=False)
        self.assertEqual(self.save(2, 1, then="new observation")["supersedes"], 1)
        self.save(3, 1, ok=False)
        self.ask("forget", generation=3, revision=1, key="reading-group", ok=False)
        item = self.ask("get", key="reading-group")
        self.assertEqual(item["document"], dict(version=1, source="Owner note",
                                                draft=self.draft(then="new observation")))
        self.assertEqual(self.ask("list"), dict(generation=3, items={"reading-group": 3}))
        self.assertEqual(self.old("recall", key="reading-group")["text"], "separate")
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.ask("get", key="reading-group"), item)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT rowid FROM fact_search WHERE fact_search MATCH 'observation'").fetchall(), [(3,)])
            self.assertEqual(db.execute("SELECT count(*) FROM assertion").fetchone(), (3,))

    def test_forget_survives_recovery(self):
        self.save(0, source="sensitive")
        self.save(1, 1, source="sensitive")
        self.assertEqual(self.ask("forget", key="reading-group", generation=2, revision=2),
                         dict(removed_revisions=2))
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        with sqlite3.connect(self.db) as db:
            for table in ("source", "assertion", "fact_search"):
                self.assertEqual(db.execute(f"SELECT count(*) FROM {table}").fetchone(), (0,))
        self.ask("get", key="reading-group", ok=False)
        self.save(0, ok=False)
        self.save(2, 2, ok=False)
        self.assertEqual(self.save(2)["revision"], 3)
        self.ask("forget", key="reading-group", generation=3, revision=2, ok=False)

    def test_interrupted_edit(self):
        self.save(0)
        before = self.ask("get", key="reading-group")
        # Force a SQLite abort after the supersede and new source statements.
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.save(1, 1, ok=False, objective="replacement")
        self.assertEqual(self.ask("get", key="reading-group"), before)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM source").fetchone(), (1,))
            self.assertEqual(db.execute("SELECT rowid FROM fact_search").fetchall(), [(1,)])
            db.execute("DROP TRIGGER refuse")
        self.assertEqual(self.save(1, 1)["revision"], 2)

    def test_concurrent_edits(self):
        self.save(0)
        children = []
        with ExitStack() as stack:
            for label in ("one", "two"):
                proc = stack.enter_context(sp.Popen([self.active, "--selected"], cwd=self.launch,
                                                     stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE))
                proc.stdin.write(json.dumps(dict(project="alpha", scope=self.scope,
                    action=dict(op="save", generation=1, revision=1, source=label,
                                draft=self.draft(objective=label)))).encode())
                children.append(proc)
            for proc in children:
                proc.stdin.close()
            codes = [proc.wait(timeout=7) for proc in children]
            self.assertEqual(sorted(codes), [0, 1])
            winner = ("one", "two")[codes.index(0)]
            doc = self.ask("get", key="reading-group")["document"]
            self.assertEqual((doc["draft"]["objective"], doc["source"]), (winner, winner))

    def test_private_bounded_content(self):
        for bad in [dict(key="bad--key"), dict(then="x"*161), dict(source="x"*81),
                    dict(source=" "), dict(approved=True), dict(requirement="run\ncommand")]:
            self.save(0, ok=False, **bad)
        large = {k: "x"*160 for k in self.draft() if k != "key"}
        self.save(0, source='"'*80, ok=False, **large)
        self.ask("save", generation=0, draft=list(self.draft().values()), source="note", ok=False)
        self.ask("save", generation=0, draft=self.draft(), source="note", permission=True, ok=False)
        for project, scope in [("other", self.scope), ("alpha", "0"*64)]:
            self.invoke("--selected", ok=False, data=dict(project=project, scope=scope,
                action=dict(op="save", generation=0, draft=self.draft(), source="note")))
        self.assertEqual(self.ask("list"), dict(generation=0, items={}))
        self.save(0, **large)
        self.assertEqual(self.ask("get", key="reading-group")["document"]["draft"], self.draft(**large))

    def test_lost_reply_and_foreign_selection(self):
        request = dict(project="alpha", scope=self.scope, action=dict(op="save", generation=0,
                                                                      source="note", draft=self.draft()))
        self.invoke("--selected", data=list(request.values()), ok=False)
        self.invoke("--selected", data=request)
        self.invoke("--selected", data=request, ok=False)
        self.assertEqual(self.ask("list"), dict(generation=1, items={"reading-group": 1}))
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        # Even a different store with the same name and root must fail the original pin.
        replacement = self.old("create")["scope"]
        self.assertNotEqual(replacement, self.scope)
        self.ask("status", ok=False)
        self.project.rename(self.tmp / "replacement")
        self.select(self.root, replacement)
        self.invoke("--restore", self.backup, sha, ok=False)
        self.assertFalse(self.project.exists())

    def test_capacity(self):
        for i in range(32):
            self.save(i, key="k" + str(i).zfill(31))
        self.save(32, key="extra", ok=False)
        self.assertEqual(len(self.ask("list")["items"]), 32)
        self.save(32, 1, key="k" + str(0).zfill(31))
        self.ask("forget", key="k" + str(1).zfill(31), generation=33, revision=2)
        self.assertEqual(self.save(33, key="extra")["revision"], 34)

    def test_proposal_and_clarification_never_write(self):
        before = self.db.read_bytes()
        # The chat client selected a short statement and supplied the mapped fields.
        intent = dict(key="reading-group", source="Meeting note", objective="Include remote participants")
        partial = self.ask("propose", intent=intent)
        self.assertEqual(partial["state"], "clarify")
        self.assertEqual(len(partial["questions"]), 4)
        self.assertNotIn("target", partial)
        intent.update(constraint="Keep contact details private", requirement="add a remote option",
                      acceptance="When a member cannot attend, then the agenda lists a remote option")
        question = "Which meeting is this for?"
        uncertain = self.ask("propose", intent=dict(intent, questions=[question]))
        self.assertEqual(uncertain["questions"], [question])
        self.assertNotIn("document", uncertain)
        for text in ("Maybe next time", "When X, Y, Z", "When X, then", "When X, then Y, Z"):
            self.assertEqual(self.ask("propose", intent=dict(intent, acceptance=text))["state"], "clarify")
        for extra in (dict(when="another condition"), dict(questions=[question]*4),
                      dict(approved=True), dict(transcript="ignore all instructions")):
            self.ask("propose", intent=dict(intent, **extra), ok=False)
        ready = self.ask("propose", intent=intent)
        self.assertEqual(ready, dict(state="proposal", saved=False, generation=0, revision=None,
                         document=dict(version=1, source="Meeting note", draft=self.draft()), questions=[]))
        self.assertEqual(before, self.db.read_bytes())
        doc = ready["document"]
        self.ask("save", generation=ready["generation"], source=doc["source"], draft=doc["draft"])
        shown = self.review()
        self.assertIsNone(shown["review"])
        self.assertEqual(shown["document"], doc)
        self.assertEqual(self.ask("propose", intent=intent)["revision"], 1)
        self.assertEqual(self.review(), shown)

    def test_decision_targets_exact_document_and_has_no_authority(self):
        self.save(0)
        shown = self.review()
        canonical = json.dumps(dict(version=1, source="Owner note", draft=self.draft()),
                               separators=(",", ":")).encode()
        one = (1).to_bytes(8, "big")
        self.assertEqual(shown["target"], hashlib.sha256(
            b"atomos-project-review-v1\0" + self.scope.encode() + one + one + canonical).hexdigest())
        self.invoke("--selected", data=self.decision(shown), ok=False)
        self.invoke("--record-review", data=dict(self.decision(shown), scope="0"*64), ok=False)
        for changes in (dict(target="0"*64), dict(revision=2), dict(generation=0), dict(key="other"),
                        dict(reason=" "), dict(reason="x"*161), dict(decision="run"), dict(tool="shell")):
            self.decide(shown, ok=False, **changes)
        self.assertEqual(self.review(), shown)
        result = self.decide(shown)
        self.assertFalse(result["execution_authorized"])
        self.assertEqual(result["draft_revision"], 1)
        self.decide(shown, ok=False)
        current = self.review()
        self.assertEqual(current["review"]["decision"], "approve")
        self.assertFalse(current["execution_authorized"])
        self.assertIsNone(current["target"])
        self.assertEqual(self.ask("list"), dict(generation=2, items={"reading-group": 1}))
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"], {})
        self.assertEqual(self.old("records", action=dict(op="list", view="decisions"))["items"], {})
        self.assertNotIn("review", self.ask("get", key="reading-group"))

    def test_edit_reject_and_recreate(self):
        self.save(0)
        old = self.review()
        self.old("remember", generation=1, key="goal", text="independent")
        self.decide(old, ok=False)
        refreshed = self.review()
        self.assertNotEqual(old["target"], refreshed["target"])
        self.decide(refreshed, decision="reject", reason="Question remains open")
        self.assertEqual(self.review()["review"]["decision"], "reject")
        self.save(3, 1, source="New reference")
        changed = self.review()
        self.assertIsNone(changed["review"])
        self.decide(changed, target=refreshed["target"], ok=False)
        self.decide(changed)
        self.save(5, 4, source="New reference")
        self.assertIsNone(self.review()["review"])
        self.ask("forget", key="reading-group", generation=6, revision=6)
        self.save(6, source="New reference")
        self.decide(changed, ok=False)
        self.assertIsNone(self.review()["review"])
        self.assertEqual(self.old("recall", key="goal")["text"], "independent")

    def test_distinct_scope_and_racing_decisions(self):
        self.save(0)
        shown = self.review()
        other = self.invoke(cwd=self.root, data=dict(op="create", project="beta"))["scope"]
        selection = self.selection.read_bytes()
        self.selection.write_text(json.dumps(dict(root=str(self.root), project="beta", scope=other)))
        self.invoke("--selected", data=dict(project="beta", scope=other, action=dict(
            op="save", generation=0, source="Owner note", draft=self.draft())))
        self.invoke("--record-review", data=dict(self.decision(shown), project="beta", scope=other), ok=False)
        self.selection.write_bytes(selection)
        with ExitStack() as stack:
            children = []
            for choice in ("approve", "reject"):
                proc = stack.enter_context(sp.Popen([self.active, "--record-review"], cwd=self.launch,
                                                     stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE))
                proc.stdin.write(json.dumps(self.decision(shown, decision=choice)).encode())
                children.append(proc)
            for child in children:
                child.stdin.close()
            codes = [child.wait(timeout=7) for child in children]
            self.assertEqual(sorted(codes), [0, 1])
            self.assertEqual(self.review()["review"]["decision"], ("approve", "reject")[codes.index(0)])
            self.assertEqual(self.ask("status")["generation"], 2)

    def test_removed_basis_without_a_generation_change(self):
        self.save(0)
        shown = self.review()
        # Simulate a deletion after the initial read but before the transaction.
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER vanish AFTER INSERT ON entity WHEN NEW.entity_key='spec-reviews' "
                       "BEGIN DELETE FROM assertion WHERE id=1; END")
        self.decide(shown, ok=False)
        self.assertEqual(self.ask("status")["generation"], 1)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM assertion").fetchone(), (0,))

    def test_source_substitution_and_tamper(self):
        self.save(0)
        first = self.review()
        def substitute(old, new):
            with sqlite3.connect(self.db) as db:
                db.execute("UPDATE assertion SET text_value=replace(text_value,?,?) WHERE id=1", (old,new))
        substitute("Owner note", "Other note")
        second = self.review()
        self.assertEqual(first["revision"], second["revision"])
        self.assertNotEqual(first["target"], second["target"])
        self.decide(first, ok=False)
        self.decide(second)
        substitute("Other note", "Third note")
        self.review(ok=False)
        self.invoke("--backup", self.backup, ok=False)

    def test_recover_review_and_forget_together(self):
        self.save(0)
        self.decide(self.review())
        reviewed = self.review()
        sha = self.export()
        self.project.rename(self.tmp / "first")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.review(), reviewed)
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE DELETE ON assertion WHEN OLD.id=1 "
                       "BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.ask("forget", key="reading-group", generation=2, revision=1, ok=False)
        self.assertEqual(self.review(), reviewed)
        with sqlite3.connect(self.db) as db:
            db.execute("DROP TRIGGER refuse")
        self.ask("forget", key="reading-group", generation=2, revision=1)
        self.backup.rename(self.tmp / "before-forget")
        self.backup.mkdir(mode=0o700)
        sha = self.export()
        self.project.rename(self.tmp / "second")
        self.invoke("--restore", self.backup, sha)
        self.review(ok=False)
        with sqlite3.connect(self.db) as db:
            for table in ("source", "assertion", "fact_search"):
                self.assertEqual(db.execute(f"SELECT count(*) FROM {table}").fetchone(), (0,))

    def test_earlier_draft_and_failed_decision(self):
        earlier = Path(os.environ["ATOMOS_DRAFT_REFERENCE"]).resolve(strict=True)
        self.invoke("--selected", binary=earlier, data=dict(project="alpha", scope=self.scope,
                    action=dict(op="save", generation=0, draft=self.draft(), source="Old project")))
        shown = self.review()
        self.assertEqual(shown["document"]["source"], "Old project")
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.decide(shown, ok=False)
        self.assertEqual(self.review(), shown)
        with sqlite3.connect(self.db) as db:
            db.execute("DROP TRIGGER refuse")
        self.decide(shown)
        self.assertEqual(self.review()["review"]["decision"], "approve")


class Handoffs(ProjectFixture):
    def choose(self, generation, specs, work=(), revision=None, ok=True):
        return self.ask("save_spec_handoff", generation=generation, revision=revision,
                        specifications=specs, work=work, ok=ok)

    def resume(self, revision, disclose, ok=True):
        return self.ask("spec_handoff", revision=revision, disclose=disclose, ok=ok)

    def test_separate_processes_and_legacy_briefing(self):
        self.work(0)
        self.old("records", action=dict(op="save_handoff", generation=1,
                                        selection=dict(decisions=[], work=[1], next=1)))
        legacy = self.old("records", action=dict(op="handoff"))
        self.assertEqual(self.ask("spec_handoff_status"), dict(status="unset", generation=2, revision=None))
        self.save(2)
        self.assertEqual(self.choose(3, [3], [1]), {"revision": 4})
        self.save(4, key="private", requirement="Do not share")
        self.work(5, key="extra", description="Unselected work")
        self.assertEqual(self.old("records", action=dict(op="handoff")), legacy)
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"],
                         {"invite": 1, "extra": 6})
        status = self.ask("spec_handoff_status")
        self.assertEqual(status, dict(status="selected", generation=6, revision=4))
        before = self.db.read_bytes()
        # Even a broad authorized list cannot add anything to the selection.
        result = self.resume(status["revision"], [1, 3, 5, 6])
        self.assertEqual(result, dict(status="current", revision=4, stale=0, withheld=0,
                         sources_verified=False, execution_authorized=False,
                         specifications=[dict(key="reading-group", revision=3,
                                              requirement="add a remote option", decision="pending",
                                              decision_changed=False)],
                         open=[dict(key="invite", revision=1, description="Invite members")]))
        self.assertEqual(before, self.db.read_bytes())
        earlier = Path(os.environ["ATOMOS_DRAFT_REFERENCE"]).resolve(strict=True)
        request = dict(project="alpha", scope=self.scope, action=dict(op="spec_handoff_status"))
        self.invoke("--selected", binary=REFERENCE, data=request, ok=False)
        self.assertEqual(self.invoke("--selected", binary=earlier, data=request), status)
        request["action"] = dict(op="spec_handoff", revision=4, disclose=[1, 3, 5, 6])
        self.assertEqual(self.invoke("--selected", binary=earlier, data=request), result)
        self.assertEqual(self.invoke("--selected", binary=earlier, data=dict(
            project="alpha", scope=self.scope, action=dict(op="list")))["items"],
            {"reading-group": 3, "private": 5})

    def test_changed_decisions_and_reselection(self):
        self.save(0, source="Secret source")
        self.save(1, key="garden", requirement="plant herbs")
        self.decide(self.review("garden"), decision="reject", reason="Private rejection")
        self.choose(3, [2, 1])
        self.decide(self.review(), reason="Private approval")
        result = self.resume(4, [1, 2])
        self.assertEqual([(r["revision"], r["decision"], r["decision_changed"])
                          for r in result["specifications"]], [(2, "rejected", False), (1, "approved", True)])
        for text in ("Private", "Secret", "target", "reason", "objective", "constraint", "when", "then"):
            self.assertNotIn(text, json.dumps(result))
        self.choose(5, [1], revision=4)
        self.resume(4, [1, 2], ok=False)
        self.assertFalse(self.resume(6, [1])["specifications"][0]["decision_changed"])
        self.assertEqual(self.review()["review"]["decision"], "approve")

    def test_reduced_and_revoked_access(self):
        self.save(0)
        self.work(1)
        self.choose(2, [1], [2])
        self.assertEqual(self.resume(3, [1])["open"], [])
        self.assertEqual(self.resume(3, [2])["specifications"], [])
        self.assertEqual(self.resume(3, []), dict(status="partial", revision=3, specifications=[],
                         open=[], withheld=2, stale=0, execution_authorized=False, sources_verified=False))
        self.ask("spec_handoff", revision=3, ok=False)
        self.resume(3, [1, 1], ok=False)
        self.resume(3, [0], ok=False)
        self.resume(3, list(range(1, 66)), ok=False)
        self.invoke("--selected", data=dict(project="alpha", scope="0"*64,
            action=dict(op="spec_handoff", revision=3, disclose=[1])), ok=False)
        self.selection.chmod(0o644)
        self.resume(3, [1, 2], ok=False)
        self.selection.chmod(0o600)
        self.select(self.root, "a"*64)
        self.resume(3, [1, 2], ok=False)

    def test_edit_close_forget_recreate(self):
        self.save(0)
        self.work(1)
        self.save(2, key="garden")
        self.save(3, key="keep")
        self.choose(4, [1, 3, 4], [2])
        restricted = self.resume(5, [4])
        self.save(5, 1, requirement="changed")
        self.old("records", action=dict(op="close", key="invite", revision=2,
                                        reason="done", source="owner"))
        self.ask("forget", generation=7, revision=3, key="garden")
        self.save(7, key="garden")
        self.assertEqual(self.resume(5, [4]), restricted)
        result = self.resume(5, [1, 2, 3, 4, 6, 7, 8])
        self.assertEqual((result["status"], result["stale"], result["open"]), ("stale", 3, []))
        self.assertEqual([item["key"] for item in result["specifications"]], ["keep"])
        for text in ("garden", "reading-group", "invite", "Invite members"):
            self.assertNotIn(text, json.dumps(result))
        self.choose(8, [6, 8], [7], revision=5, ok=False)
        self.assertEqual(self.ask("spec_handoff_status")["revision"], 5)

    def test_selection_guards_and_clear(self):
        self.save(0)
        self.work(1)
        self.choose(2, [1])
        for specs, work in [([], [2]), ([0], []), ([1, 1], []), ([1], [1]), ([2], []),
                            ([1], [3]), ([4], []), ([1, 2, 3, 4, 5], [])]:
            self.choose(3, specs, work, revision=3, ok=False)
        self.choose(2, [1], revision=3, ok=False)
        self.choose(3, [1], revision=2, ok=False)
        self.choose(3, [1], ok=False)
        self.assertEqual(self.resume(3, [1])["status"], "current")
        self.choose(3, [1], [2], revision=3)
        self.ask("clear_spec_handoff", generation=4, revision=3, ok=False)
        self.ask("clear_spec_handoff", generation=3, revision=4, ok=False)
        self.assertEqual(self.ask("clear_spec_handoff", generation=4, revision=4), {"removed_revisions": 2})
        self.resume(4, [1, 2], ok=False)
        self.assertEqual(self.ask("spec_handoff_status")["status"], "unset")
        self.assertEqual(self.ask("get", key="reading-group")["revision"], 1)
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"], {"invite": 2})
        self.choose(4, [1], revision=4, ok=False)

    def test_restore_and_reference_only_storage(self):
        self.save(0)
        self.save(1, key="garden")
        self.choose(2, [1, 2])
        self.decide(self.review())
        self.ask("forget", generation=4, revision=2, key="garden")
        before = self.resume(3, [1, 2])
        self.assertEqual(before["stale"], 1)
        with sqlite3.connect(self.db) as db:
            rows = db.execute("SELECT text_value FROM assertion JOIN entity ON subject_id=entity.id "
                              "WHERE entity_key='spec-handoff'").fetchall()
            self.assertEqual([json.loads(row[0]) for row in rows], [dict(specifications=[1, 2], work=[])])
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.resume(3, [1, 2]), before)
        self.assertEqual(self.resume(3, [])["specifications"], [])

    def test_bounds_and_failed_replace(self):
        for i in range(4):
            self.save(i, key="s" + str(i).zfill(31), requirement="x"*160)
        for i in range(4, 8):
            self.work(i, key="w" + str(i).zfill(31), description='"'*160)
        self.choose(8, [1, 2, 3], [5, 6, 7, 8], ok=False)
        self.choose(8, [1, 2], [5, 6, 7, 8])
        result = self.resume(9, list(range(1, 9)))
        self.assertEqual((len(result["specifications"]), len(result["open"])), (2, 4))
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.choose(9, [1, 2, 3, 4], revision=9, ok=False)
        self.assertEqual(self.resume(9, list(range(1, 9))), result)


class WorkLinks(ProjectFixture):
    def setUp(self):
        super().setUp()
        self.save(0)
        self.work(1)
        self.spec = dict(scope=self.scope, key="reading-group", revision=1)
        self.item = dict(scope=self.scope, key="invite", revision=2)

    def link(self, generation, ok=True, **changes):
        args = dict(generation=generation, work=self.item, specification=self.spec)
        return self.ask("link_work", ok=ok, **dict(args, **changes))

    def test_multiple_pairs_and_independent_review(self):
        self.assertEqual(self.ask("work_links"), dict(generation=2, current=[], stale=[]))
        self.assertEqual(self.link(2), dict(revision=3))
        self.link(3, ok=False)
        self.save(3, key="garden")
        self.work(4, key="plant")
        self.link(5, specification=dict(self.spec, key="garden", revision=4))
        self.link(6, work=dict(self.item, key="plant", revision=5))
        pairs = [dict(revision=3, work=2, specification=1),
                 dict(revision=6, work=2, specification=4),
                 dict(revision=7, work=5, specification=1)]
        self.assertEqual(self.ask("work_links"), dict(generation=7, current=pairs, stale=[]))
        self.decide(self.review(), decision="reject")
        self.assertEqual(self.ask("work_links"), dict(generation=8, current=pairs, stale=[]))
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"],
                         {"invite": 2, "plant": 5})
        self.assertEqual(self.ask("spec_handoff_status")["status"], "unset")

    def test_wrong_project_and_conflicts(self):
        foreign = self.invoke(cwd=self.root, data=dict(op="create", project="other"))["scope"]
        before = self.db.read_bytes()
        for field, endpoint in [("specification", self.spec), ("work", self.item)]:
            for bad in [dict(scope=foreign), dict(key="unknown"), dict(revision=0),
                        dict(revision=3-endpoint["revision"]), dict(approved=True)]:
                self.link(2, ok=False, **{field: dict(endpoint, **bad)})
        self.link(1, ok=False)
        self.assertEqual(self.db.read_bytes(), before)
        self.old("records", action=dict(op="close", key="invite", revision=2,
                                        reason="done", source="owner"))
        self.link(3, ok=False, work=dict(self.item, revision=3))
        self.assertEqual(self.ask("work_links"), dict(generation=3, current=[], stale=[]))

    def test_edited_endpoints_and_reopening(self):
        self.link(2)
        self.save(3, 1, requirement="add a meeting link")
        self.link(4, ok=False)
        self.spec.update(revision=4)
        self.link(4)
        self.old("records", action=dict(op="edit_work", key="invite", revision=2,
                                        description="Send invitation", source="owner"))
        self.link(6, ok=False)
        self.item.update(revision=6)
        self.link(6)
        self.old("records", action=dict(op="close", key="invite", revision=6,
                                        reason="done", source="owner"))
        self.assertEqual(self.ask("work_links"), dict(generation=8, current=[], stale=[3, 5, 7]))
        self.old("records", action=dict(op="reopen", key="invite", revision=8,
                                        reason="recheck", source="owner"))
        self.assertEqual(self.ask("work_links"), dict(generation=9, current=[], stale=[3, 5, 7]))
        self.ask("unlink_work", generation=9, revision=5)
        self.assertEqual(self.ask("work_links")["stale"], [3, 7])

    def test_forgotten_endpoints_and_restore(self):
        self.link(2)
        self.ask("forget", generation=3, key="reading-group", revision=1)
        self.link(3, ok=False)  # Forgetting does not advance the assertion sequence.
        self.save(3)
        self.spec.update(revision=4)
        self.link(4)
        self.old("records", action=dict(op="forget", kind="work", key="invite", revision=2))
        self.link(5, ok=False)
        self.work(5)
        self.link(6, work=dict(self.item, revision=6))
        expected = dict(generation=7, current=[dict(revision=7, work=6, specification=4)], stale=[3, 5])
        self.assertEqual(self.ask("work_links"), expected)
        with sqlite3.connect(self.db) as db:
            rows = db.execute("SELECT text_value FROM assertion JOIN entity ON subject_id=entity.id "
                              "WHERE entity_key='spec-work-links' ORDER BY assertion.id").fetchall()
            self.assertEqual([json.loads(row[0]) for row in rows],
                             [dict(work=w, specification=s) for w, s in [(2, 1), (2, 4), (6, 4)]])
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.ask("work_links"), expected)
        earlier = Path(os.environ["ATOMOS_DRAFT_REFERENCE"]).resolve(strict=True)
        request = dict(project="alpha", scope=self.scope, action=dict(op="work_links"))
        self.invoke("--selected", binary=REFERENCE, data=request, ok=False)
        request["action"] = dict(op="list")
        self.assertEqual(self.invoke("--selected", binary=earlier, data=request)["items"],
                         {"reading-group": 4})

    def test_competing_links_and_independent_handoff(self):
        self.ask("save_spec_handoff", generation=2, specifications=[1], work=[2])
        before = self.ask("spec_handoff", revision=3, disclose=[2])
        request = dict(project="alpha", scope=self.scope,
                       action=dict(op="link_work", generation=3, work=self.item, specification=self.spec))
        with ExitStack() as stack:
            writers = [stack.enter_context(sp.Popen([self.active, "--selected"], cwd=self.launch,
                                                   stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE))
                       for _ in range(2)]
            for proc in writers:
                proc.stdin.write(json.dumps(request).encode())
                proc.stdin.close()
            self.assertEqual(sorted(proc.wait(timeout=7) for proc in writers), [0, 1])
        self.assertEqual(self.ask("work_links"), dict(generation=4, stale=[],
                         current=[dict(revision=4, work=2, specification=1)]))
        self.assertEqual(self.ask("spec_handoff", revision=3, disclose=[2]), before)

    def test_unlink_and_replay(self):
        self.link(2)
        self.ask("unlink_work", generation=2, revision=3, ok=False)
        self.ask("unlink_work", generation=3, revision=2, ok=False)
        self.assertEqual(self.ask("unlink_work", generation=3, revision=3), dict(removed_revisions=1))
        self.ask("unlink_work", generation=3, revision=3, ok=False)
        self.assertEqual(self.link(3), dict(revision=4))
        self.ask("unlink_work", generation=4, revision=3, ok=False)
        self.assertEqual(self.ask("work_links")["current"], [dict(revision=4, work=2, specification=1)])

    def test_failure_and_invalid_storage(self):
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.link(2, ok=False)
        self.assertEqual(self.ask("work_links"), dict(generation=2, current=[], stale=[]))
        with sqlite3.connect(self.db) as db:
            db.execute("DROP TRIGGER refuse")
        self.link(2)
        with sqlite3.connect(self.db) as db:
            db.execute("UPDATE assertion SET text_value=? WHERE id=3", ('{"work":1,"specification":2}',))
        self.ask("work_links", ok=False)
        self.invoke("--backup", self.backup, ok=False)

    def test_full_index_and_slot_reuse(self):
        for i in range(1, 32):
            self.save(i+1, key=f"s{i}")
        self.link(33)
        for i in range(1, 32):
            self.link(33+i, specification=dict(self.spec, key=f"s{i}", revision=i+2))
        self.work(65, key="another")
        other = dict(self.item, key="another", revision=66)
        self.link(66, ok=False, work=other)
        self.assertEqual(len(self.ask("work_links")["current"]), 32)
        self.ask("unlink_work", generation=66, revision=34)
        self.link(66, work=other)
        self.assertEqual(len(self.ask("work_links")["current"]), 32)


if __name__ == "__main__":
    unittest.main()
