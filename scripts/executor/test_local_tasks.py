"""Disposable task execution on an existing repository. No project scripts run."""
from pathlib import Path
import json
import os
import subprocess
import runpy
import unittest

Work = runpy.run_path(str(Path(__file__).resolve().parents[1]/"test-workspace-work.py"))["Work"]


class Local(Work):
    def plan_steps(self, steps):
        plan = dict(objective="Review the existing project", assumptions=[], questions=[],
                    tasks=[dict(source=text, action=text, check="Provide the observed result.", after=deps)
                           for text, deps in steps])
        receipt = dict(source="b"*64, simulated=False, verified=False, outcome="answered",
                       input=19, output=54, plan=plan)
        return self.prepare_app(" ".join(s for s, _ in steps), receipt, [])

    def sample(self, script=""):
        (self.checkout/"index.html").write_text(
            '<title>Reading list</title>\n<button>Next page</button>\n<script>'+script+'</script>')
        (self.checkout/"README.md").write_text("# Original text\n")
        (self.checkout/"tests.js").write_text("throw Error('must never run')")
        spec = self.checkout/"openspec/specs/library/spec.md"
        spec.parent.mkdir(parents=True)
        spec.write_text("### Requirement: Catalog\nThe list SHALL show the next page.\n")
        self.git("add", ".")
        self.git("commit", "-qm", "source")
        return self.git("rev-parse", "HEAD")

    def run_plan(self, args):
        plan = self.action("build_tasks", **args)
        self.assertTrue(plan["local_tasks"])
        self.assertEqual(plan["authorized_requests"], 0)
        self.action("build_tasks", 409, self.project, **args)
        self.action("build_tasks", 409, target="stale", **args)
        self.action("design_tasks", 409, **args)
        target = plan["target"]
        job = self.action("build_tasks", target=target, **args)
        self.assertEqual(job, self.action("build_tasks", target=target, **args))
        self.assertEqual(job["state"], "queued")
        self.assertIsNone(self.commit_control("next"))
        self.commit_drain()
        return job["task"]

    def steps(self):
        rows = self.action("task_queue", offset=0)["items"]
        return [r for r in rows if r["kind"] == "step"]

    def guide(self):
        base = self.sample()
        args = self.plan_steps([
            ("Inventory the repository files.", []),
            ("Review the OpenSpec requirements.", [1]),
            ("Check storage after reopening.", [1]),
            ("Update README.md with storage findings.", [2, 3]),
            ("Audit the documented storage outcome.", [4]),
            ("Compare the final diff.", [4])])
        (self.checkout/"notes").write_text("untouched")
        self.git("add", "notes")
        before = self.git("status", "--porcelain")
        task = self.run_plan(args)
        self.assertEqual(self.git("status", "--porcelain"), before)
        self.assertEqual(self.git("rev-parse", "HEAD"), base)
        self.assertEqual(self.git("rev-list", "--count", "--all"), "1")
        self.assertEqual((self.checkout/"README.md").read_text(), "# Original text\n")
        self.action("task_guide", 409, self.project, task=task)
        self.action("task_guide", 409, task="f"*64)
        guide = self.action("task_guide", task=task)
        self.assertEqual(self.git("diff-tree", "-r", "--name-only", base, guide["tree"]), "README.md")
        doc = guide["text"]
        self.assertTrue(doc.startswith("# Original text\n"))
        self.assertEqual(self.git("show", guide["tree"]+":README.md"), doc.strip())
        for fact in ["Reading list", "Next page", "node tests.js", "Unsupported", "SHALL show"]:
            self.assertIn(fact, doc)
        self.assertNotIn("untouched", doc)
        rows = self.steps()
        self.assertEqual([r["state"] for r in rows],
                         ["checked", "review_needed", "unsupported", "review_needed", "checked", "checked"])
        self.assertTrue(all(r["evidence"] for r in rows))
        self.assertEqual(self.page()["progress"]["checked_tasks"], 3)
        self.commit_drain()
        self.assertEqual(self.action("task_guide", task=task), guide)
        self.assertEqual(self.steps(), rows)

    def blocked(self):
        self.sample("localStorage.getItem('demo')")
        args = self.plan_steps([
            ("Inspect the repository.", []),
            ("Run arbitrary shell commands and publish the results.", [1]),
            ("Update README.md with results.", [2]),
            ("Verify persistence after reopening.", [1])])
        task = self.run_plan(args)
        rows = self.steps()
        self.assertEqual([r["state"] for r in rows], ["checked", "blocked", "held", "blocked"])
        self.assertIn("localstorage", rows[-1]["evidence"])
        self.action("task_guide", 409, task=task)
        self.assertIsNone(self.commit_control("next"))

    def files(self):
        base = self.sample()
        args = self.plan_steps([
            ("Verify that index.html and tests.js exist.", []),
            ("Confirm that docs/missing.md is tracked.", []),
            ("Inspect the repository files.", [2]),
            ("Review the existing README.md.", [1])])
        task = self.run_plan(args)
        rows = self.steps()
        self.assertEqual([r["state"] for r in rows], ["checked", "blocked", "held", "review_needed"])
        self.assertIn("2 of 2", rows[0]["evidence"])
        self.assertIn("0 of 1", rows[1]["evidence"])
        self.assertEqual(self.git("rev-parse", "HEAD"), base)
        self.action("task_guide", 409, task=task)

    def protected(self):
        self.sample()
        args = self.plan_steps([
            ("Inspect the repository structure.", []),
            ("Update README.md.", [1])])
        guide = self.checkout / "README.md"
        guide.unlink()
        guide.symlink_to("index.html")
        self.git("add", "README.md")
        self.git("commit", "-qm", "link")
        task = self.run_plan(args)
        self.assertEqual(self.page()["progress"]["last_build"], "blocked")
        self.assertTrue(guide.is_symlink())
        self.action("task_guide", 409, task=task)
        self.assertNotIn("local_result", self.page()["progress"])

    def legacy(self):
        self.sample()
        args = self.plan_steps([("Inspect the repository structure.", []), ("Update README.md.", [1])])

        def legacy_action(**fields):
            action = dict(kind="design_tasks", **args, **fields)
            payload = dict(kind="work", project=self.child, action=action)
            result = subprocess.check_output(
                [os.environ["ATOMOS_PREVIOUS_PROJECTS"], "--workspace", self.project],
                env={}, cwd=self.root, input=json.dumps(payload), text=True, timeout=10)
            return json.loads(result)["result"]

        original = legacy_action(target=legacy_action()["target"])
        self.assertEqual(original["state"], "waiting")
        self.assertEqual(self.page()["progress"]["local_offer"], args)
        self.assertIsNone(self.commit_control("next"))
        self.assertIsNone(self.commit_control("next_design", project=self.child))
        self.commit_control("disclosure", False, project=self.child, task=original["task"])
        self.commit_drain()
        self.assertEqual(self.page()["progress"]["waiting_builds"], 1)
        self.assertTrue(self.action("build_tasks", **args)["replace"])
        current = self.run_plan(args)
        self.assertNotEqual(current, original["task"])
        self.assertEqual(self.page()["progress"]["waiting_builds"], 0)
        self.assertIn("Reading list", self.action("task_guide", task=current)["text"])
        builds = self.action("task_queue", offset=0)["items"]
        self.assertEqual(sorted(r["state"] for r in builds if r["kind"] == "build"),
                         ["review_needed", "superseded"])

    def drift(self):
        self.sample()
        args = self.plan_steps([("Inspect the repository structure.", []), ("Create README.md.", [1])])
        preview = self.action("build_tasks", **args)
        self.git("commit", "--allow-empty", "-qm", "changed")
        self.action("build_tasks", 409, target=preview["target"], **args)
        current = self.action("build_tasks", **args)
        self.action("build_tasks", target=current["target"], **args)
        self.git("commit", "--allow-empty", "-qm", "changed again")
        self.commit_drain()
        self.assertEqual(self.page()["progress"]["last_build"], "blocked")
        self.assertNotIn("local_result", self.page()["progress"])
        self.assertEqual(self.git("rev-list", "--count", "--all"), "3")


if __name__ == "__main__":
    os.umask(0o077)
    suite = unittest.TestSuite(Local(name) for name in ("guide", "blocked", "drift", "files", "protected"))
    if os.environ.get("ATOMOS_PREVIOUS_PROJECTS"):
        suite.addTest(Local("legacy"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
