"""One-draft interchange against the pinned CLI in disposable projects."""
import json
import os
from pathlib import Path
import runpy
import sqlite3
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
ProjectFixture = runpy.run_path(str(ROOT / "scripts/test-project-specs.py"))["ProjectFixture"]
CLI = ROOT / "tools/openspec/bin/openspec"
FIXTURES = ROOT / "crates/atomos-spec/fixtures"


class Exchange(ProjectFixture):
    def setUp(self):
        super().setUp()
        self.key = "reading-group"
        self.fields = json.loads((FIXTURES / "draft.json").read_text())
        self.save(0, source="Private source", **self.fields)
        self.base = self.snapshot()

    def snapshot(self, revision=1, profile="restricted", ok=True):
        return self.ask("export_spec", key=self.key, revision=revision, profile=profile, ok=ok)

    def preview(self, snapshot, ok=True):
        return self.ask("preview_import", input=snapshot, ok=ok)

    def edit(self, old="offer a remote", new="organize a remote", revision=1):
        return dict(self.base, revision=revision, markdown=self.base["markdown"].replace(old, new))

    def transition(self, op, generation, revision, ok=True):
        return self.ask(op, key=self.key, generation=generation, revision=revision, ok=ok)

    def test_round_trip_and_upstream(self):
        expected = (FIXTURES / "expected.md").read_text()
        full = self.snapshot(profile="full")
        self.assertEqual(full["markdown"], expected)
        self.assertEqual(self.base["markdown"], expected.replace(self.fields["objective"], "Withheld by owner.")
                         .replace(self.fields["constraint"], "Withheld by owner."))
        before = self.db.read_bytes()
        spec = self.tmp / "openspec/specs/reading-group/spec.md"
        spec.parent.mkdir(parents=True)
        for snapshot in (self.base, full):
            self.assertEqual(self.preview(snapshot)["state"], "unchanged")
            spec.write_text(snapshot["markdown"])
            report = json.loads(subprocess.check_output(
                [CLI, "validate", "--specs", "--strict", "--no-interactive", "--json"],
                cwd=self.tmp, timeout=20, stderr=subprocess.PIPE))
            self.assertEqual([(x["id"], x["valid"]) for x in report["items"]], [(self.key, True)])
            self.assertNotIn("Private source", json.dumps(snapshot))
            self.assertNotIn(self.scope, json.dumps(snapshot))
        self.assertEqual(before, self.db.read_bytes())

    def test_unknown_malformed_or_relabelled_input(self):
        text = self.base["markdown"]
        before = self.db.read_bytes()
        for bad in [text + "## Notes\n", text + text, text.rstrip(), text.replace("SHALL", "may"),
                    text.replace(self.key, "other"), text.replace("Withheld by owner.", "New purpose", 1),
                    text.replace("offer", "[link](file)"), text.replace("offer", "<!-- hidden -->"),
                    text.replace("offer", "x"*161), text.replace("offer", "www.example"),
                    text.replace("offer", "offer\u0000"), text.replace("WHEN", "THEN"), "x"*2049]:
            self.preview(dict(self.base, markdown=bad), ok=False)
        for changes in [dict(base_revision=0), dict(base_digest="0"*64), dict(revision=2),
                        dict(profile="full"), dict(approved=True), dict(source="replacement")]:
            self.preview(dict(self.base, **changes), ok=False)
        self.snapshot(profile="everything", ok=False)
        self.assertEqual(before, self.db.read_bytes())

    def test_compare_and_conflicts(self):
        self.save(1, 1, **dict(self.fields, when="attendance is limited", objective="Local objective"))
        ready = self.preview(self.edit(revision=2))
        self.assertEqual((ready["state"], ready["local"], ready["incoming"], ready["saved"]),
                         ("ready", ["criterion"], ["requirement"], False))
        self.assertIn("attendance is limited", ready["markdown"])
        self.assertNotIn("Local objective", json.dumps(ready))
        self.assertNotIn("Owner note", json.dumps(ready))
        self.assertEqual(self.preview(dict(self.base, revision=2))["state"], "unchanged")
        # Combining opposite sides of WHEN and THEN could invent a new criterion.
        conflict = self.preview(self.edit("the agenda lists", "the notice lists", 2))
        self.assertEqual((conflict["state"], conflict["conflicts"]), ("conflict", ["criterion"]))
        self.assertNotIn("target", conflict)
        self.assertNotIn("markdown", conflict)
        self.save(2, 2, **dict(self.fields, requirement="organize a remote reading option."))
        self.assertEqual(self.preview(self.edit(revision=3))["state"], "unchanged")
        self.assertEqual(self.preview(self.edit(new="share a remote", revision=3))["conflicts"], ["requirement"])

    def test_foreign_base_and_forgotten_key(self):
        self.ask("forget", key=self.key, revision=1, generation=1)
        self.save(1, **self.fields)
        self.preview(self.edit(revision=2), ok=False)
        self.snapshot(ok=False)
        # Even an identical key, revision, source and document in a different project cannot match.
        other = self.invoke(cwd=self.root, data=dict(project="other", op="create"))["scope"]
        self.selection.write_text(json.dumps(dict(root=str(self.root), scope=other, project="other")))
        def request(action, ok=True):
            return self.invoke("--selected", data=dict(project="other", scope=other, action=action), ok=ok)
        request(dict(op="save", generation=0, draft=self.fields, source="Private source"))
        request(dict(op="preview_import", input=self.edit()), ok=False)

    def test_archive_recovery_and_forget(self):
        self.decide(self.review())
        self.ask("save_spec_handoff", generation=2, specifications=[1], work=[])
        self.transition("archive", 2, 1, ok=False)
        self.transition("archive", 3, 1)
        self.assertEqual(self.ask("list")["items"], {})
        self.assertEqual(self.ask("archived")["items"], {self.key: 4})
        self.assertEqual(self.ask("spec_handoff", revision=3, disclose=[1])["stale"], 1)
        self.snapshot(4, ok=False)
        self.save(4, 4, ok=False)
        self.review(ok=False)
        self.transition("archive", 4, 4, ok=False)
        sha = self.export()
        self.project.rename(self.tmp / "stopped")
        self.invoke("--restore", self.backup, sha)
        self.assertEqual(self.ask("archived")["items"], {self.key: 4})
        self.transition("reactivate", 4, 4)
        self.assertIsNone(self.review()["review"])
        self.preview(self.edit(revision=5), ok=False)
        self.assertEqual(self.preview(self.snapshot(5))["state"], "unchanged")
        self.transition("archive", 5, 5)
        self.ask("forget", generation=6, revision=6, key=self.key)
        self.assertEqual(self.ask("archived")["items"], {})
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM assertion").fetchone(), (1,))

    def apply_import(self, snapshot, preview, ok=True, **changes):
        action = dict(op="apply_import", input=snapshot, generation=preview["generation"],
                      target=preview.get("target", "0"*64))
        return self.invoke("--apply-import", ok=ok, data=dict(project="alpha", scope=self.scope,
                                                             action=dict(action, **changes)))

    def test_owner_apply_preserves_private_fields_and_invalidates_prior_links(self):
        local = dict(self.fields, objective="Updated objective", constraint="Private limits")
        self.save(1, 1, source="Current source", **local)
        self.decide(self.review())
        self.work(3)
        self.ask("link_work", generation=4, work=dict(scope=self.scope, key="invite", revision=4),
                 specification=dict(scope=self.scope, key=self.key, revision=2))
        old = self.review()
        snapshot = self.edit(revision=2)
        preview = self.preview(snapshot)
        self.assertEqual(self.apply_import(snapshot, preview),
                         dict(revision=6, review="pending", execution_authorized=False))
        self.apply_import(snapshot, preview, ok=False)
        doc = self.review()
        self.assertIsNone(doc["review"])
        self.assertEqual(doc["document"], dict(version=1, source="Current source", draft=dict(
            local, requirement="organize a remote reading option.")))
        self.assertEqual(self.ask("work_links")["stale"], [5])
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"], {"invite": 4})
        self.assertEqual(old["review"]["decision"], "approve")
        self.assertEqual(self.snapshot(6)["markdown"], snapshot["markdown"])
        earlier = Path(os.environ["ATOMOS_DRAFT_REFERENCE"])
        self.assertEqual(self.invoke("--selected", binary=earlier, data=dict(
            project="alpha", scope=self.scope, action=dict(op="get", key=self.key)))["document"], doc["document"])

    def test_mismatched_review_and_noop(self):
        snapshot = self.edit()
        preview = self.preview(snapshot)
        before = self.db.read_bytes()
        self.apply_import(self.base, self.preview(self.base), ok=False)
        self.apply_import(snapshot, preview, target="0"*64, ok=False)
        self.apply_import(self.edit(new="replace a remote"), preview, ok=False)
        self.apply_import(snapshot, preview, approved=True, ok=False)
        self.ask("apply_import", input=snapshot, generation=1, target=preview["target"], ok=False)
        self.assertEqual(self.db.read_bytes(), before)
        self.work(1)
        self.apply_import(snapshot, preview, ok=False)
        self.apply_import(snapshot, preview, generation=2, ok=False)
        self.save(2, 1, **dict(self.fields, requirement="replace the remote option"))
        conflict = self.edit(revision=3)
        self.apply_import(conflict, self.preview(conflict), ok=False)
        self.assertEqual(self.review()["revision"], 3)

    def test_full_import_and_interrupted_write(self):
        snapshot = self.snapshot(profile="full")
        snapshot["markdown"] = snapshot["markdown"].replace(self.fields["objective"], "Full edit.")
        preview = self.preview(snapshot)
        self.assertEqual(preview["incoming"], ["objective"])
        with sqlite3.connect(self.db) as db:
            db.execute("CREATE TRIGGER refuse BEFORE INSERT ON assertion BEGIN SELECT RAISE(ABORT,'stop'); END")
        self.apply_import(snapshot, preview, ok=False)
        self.assertEqual(self.snapshot(), self.base)
        with sqlite3.connect(self.db) as db:
            db.execute("DROP TRIGGER refuse")
        self.apply_import(snapshot, preview)
        self.assertEqual(self.snapshot(2, "full")["markdown"], snapshot["markdown"])

    def test_archived_slots_and_rollback(self):
        self.transition("archive", 1, 1)
        earlier = Path(os.environ["ATOMOS_DRAFT_REFERENCE"])
        self.invoke("--selected", binary=earlier, ok=False, data=dict(
            project="alpha", scope=self.scope, action=dict(op="get", key=self.key)))
        self.assertEqual(self.ask("get", key=self.key)["document"]["version"], 2)
        self.assertEqual(self.old("records", action=dict(op="list", view="open"))["items"], {})
        for i in range(31):
            self.save(2+i, key=f"other-{i}")
        self.save(33, key="extra", ok=False)
        self.transition("reactivate", 33, 2)
        self.assertEqual(len(self.ask("list")["items"]), 32)

    def test_bounded_ancestry(self):
        for revision in range(1, 33):
            self.save(revision, revision, source=f"Source {revision}", **self.fields)
        self.assertEqual(self.preview(self.edit(revision=33))["state"], "ready")
        self.save(33, 33, **self.fields)
        self.preview(self.edit(revision=34), ok=False)

    def test_historical_evidence_stays_on_original_revision(self):
        case = runpy.run_path(str(ROOT / "scripts/test-criterion-evidence.py"))["Evidence"]()
        self.addCleanup(case.doCleanups)
        case.setUp()
        case.link()
        snapshot = case.ask("export_spec", key="count", profile="restricted", revision=1)
        snapshot["markdown"] = snapshot["markdown"].replace("contains 12 records", "is flagged as failed")
        preview = case.ask("preview_import", input=snapshot)
        action = dict(op="apply_import", input=snapshot, generation=2, target=preview["target"])
        case.invoke("--apply-import", data=dict(project="alpha", scope=case.scope, action=action))
        self.assertEqual(case.verify(), dict(verification="stale", outcome=None, revision=2))
        self.assertEqual(case.worker.request("status"), case.status)


if __name__ == "__main__":
    unittest.main()
