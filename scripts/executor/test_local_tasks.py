"""Disposable task execution on an existing repository. No project scripts run."""
from pathlib import Path
import json
import os
import subprocess
import sqlite3
import runpy
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parent))
import github_publish as pub
import issue_adapter
import issue_completion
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

    def documentation(self, alternative=True, script="", extra=""):
        self.sample(script)
        self.git("rm", "-q", "README.md")
        self.git("commit", "-qm", "no prior guide")
        condition = "A saved item survives reopening"
        if alternative:
            condition += ", or document unsupported behavior with evidence"
        steps = [
            ("Create a root README.md." + extra, "Write a root README.md.", []),
            ("Task: Save one item and reopen the app.", "Check storage after reopening.", []),
            ("Task: Report the storage outcome.", "Add storage results to README.md.", [1, 2]),
            ("Check: " + condition + ".", "Audit the documented storage outcome.", [3]),
            ("Check: No unrelated changes.", "Compare the final diff.", [4])]
        plan = dict(objective="Review the reading list", assumptions=[], questions=[],
                    tasks=[dict(source=s, action=a, check="Report the observed result.", after=deps)
                           for s, a, deps in steps])
        receipt = dict(source="b"*64, simulated=False, verified=False, outcome="answered",
                       input=19, output=54, plan=plan)
        return self.prepare_app("\n".join(s for s, _, _ in steps), receipt, [])

    def alternative(self):
        args = self.documentation()
        task = self.run_plan(args)
        page = self.page()
        self.assertEqual(page["progress"]["last_build"], "verified")
        self.assertEqual(page["progress"]["checked_tasks"], 4)
        self.assertEqual(page["progress"]["reported_tasks"], 1)
        self.assertEqual([r["state"] for r in self.steps()],
                         ["verified", "reported", "verified", "checked", "checked"])
        self.assertTrue(any("Persistence remains unverified" in e.get("text", "") for e in page["events"]))
        self.assertIn("No item was created", self.action("task_guide", task=task)["text"])
        self.assertFalse((self.checkout/"README.md").exists())
        self.assertEqual(self.action("build_tasks", **args)["state"], "verified")
        self.commit_drain()
        with sqlite3.connect(self.root/"projects.db") as db:
            self.assertEqual(db.execute("SELECT count(*) FROM local_verification").fetchone(), (1,))
            self.assertEqual(db.execute("SELECT state FROM local_step WHERE ordinal=2").fetchone(), ("unsupported",))
            self.assertEqual(db.execute("SELECT count(*) FROM commit_event WHERE task=?", (task,)).fetchone(), (3,))

    def mandatory(self):
        self.run_plan(self.documentation(False))
        self.assertEqual(self.page()["progress"]["last_build"], "review_needed")
        self.assertEqual(self.steps()[1]["state"], "unsupported")

    def mixed(self):
        self.run_plan(self.documentation(extra=" Also calculate a score."))
        self.assertEqual(self.page()["progress"]["last_build"], "review_needed")

    def storage(self):
        self.run_plan(self.documentation(script="window.localStorage.getItem('item')"))
        self.assertEqual(self.page()["progress"]["last_build"], "blocked")
        self.assertEqual(self.steps()[1]["state"], "blocked")

    def literal(self):
        self.sample()
        self.run_plan(self.plan_steps([
            ("Verify that index.html and tests.js exist.", []),
            ("Confirm that openspec/specs/library/spec.md is tracked.", [1])]))
        self.assertEqual(self.page()["progress"]["last_build"], "verified")

    def merge_inbox(self):
        self.inbox_verification(merge=True)

    def inbox_verification(self, merge=False):
        # The inbox can read the proof for an adopted request, never set it.
        def inbox(kind, **fields):
            return json.loads(subprocess.check_output(
                [self.projects_binary(), "--issue-inbox", self.project,
                 "111", "example/mail", "Assistant"], cwd=self.root, env={},
                input=json.dumps(dict(kind=kind, **fields)), text=True, timeout=12))

        self.sample()
        self.git("rm", "-q", "README.md")
        self.git("commit", "-qm", "start")
        self.commit_control("enable")
        inbox("check")
        message = "Create a root README.md. Review the OpenSpec requirements and source files."
        body = json.dumps(dict(version=1, kind="create_task", project_id=self.child, intent=message))
        inbox("add", number=31, issue=93, actor=17, revision=issue_completion.revision(body),
              body=message, project=self.child)
        inbox("sent", marker=inbox("pending")["next"]["marker"])
        item, = self.chat(dict(kind="projects"))["inbox"]["items"]
        self.chat(dict(kind="review_issue", receipt=item["receipt"], decision="accept"))
        event = inbox("pending")["next"]
        ref = {k:event[k] for k in ("issue", "number", "marker")}
        inbox("sent", marker=ref["marker"])
        # Run the actual reconciler against a disposable issue and journal.
        url = "https://api.github.com/repos/example/mail"
        issue = dict(user={"id":17}, id=93, number=31, body=body, repository_url=url,
                     url=url+"/issues/31", updated_at="now", state="open", comments=1)
        reply = dict(user={"id":5}, id=100, body="Accepted", issue_url=issue["url"],
                     created_at="now", updated_at="now")
        policy = dict(repository="example/mail", replies=True, submitters=[17],
                      bot=5, close_completed={"after_issue":30})
        journal = issue_adapter.State(":memory:")
        self.addCleanup(journal.db.close)
        issue_completion.enqueue(policy, journal, issue, reply, ref["marker"])
        closes = []

        def api(path, close_reason=None):
            if path == "/issues/31/comments?per_page=30":
                return [reply], None
            self.assertEqual(path, "/issues/31")
            if close_reason:
                closes.append(close_reason)
                issue.update(state="closed", state_reason=close_reason)
            return dict(issue), None

        def reconcile():
            def proof(frame):
                self.assertEqual(frame, dict(kind="completion", **ref))
                return inbox("completion", **ref)
            issue_completion.reconcile(policy, lambda:api, proof, journal)
            return closes

        source = self.page()["events"][-1]
        link = dict(source=source["cursor"], source_revision=1)

        def private(flag, **fields):
            return json.loads(subprocess.check_output(
                [self.projects_binary(), flag, self.project], cwd=self.root, env={},
                input=json.dumps(dict(project=self.child, **link, **fields)), text=True, timeout=12))

        preview = private("--planning-rehearsal")
        title, rest = source["text"].split(". ", 1)
        plan = dict(objective="Document the reading list", assumptions=[], questions=[], tasks=[
            dict(source=title+".", action="Create README.md.", check="Cite the source.", after=[]),
            dict(source=rest, action="Review OpenSpec requirements.", check="Check excerpts.", after=[1])])
        receipt = dict(source="b"*64, simulated=False, verified=False, outcome="answered",
                       input=19, output=54, plan=plan)
        private("--import-plan", **{"import":dict(binding=preview["binding"], expected_task=receipt["source"],
                                                  receipt=receipt)})
        self.action("save_tasks", review=self.action("outline", **link)["review"])
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        task = self.run_plan(self.action("outline", **link)["build"])
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        self.assertEqual(reconcile(), [])
        self.action("publish_guide", 409, task=task)
        self.link_guide()
        self.assertEqual(self.deliver(), "idle")
        if merge:
            self.control("configure_merge", admin=True, branch="main")
        preview = self.action("publish_guide", task=task)
        self.assertEqual(preview["text"], self.action("task_guide", task=task)["text"])
        self.action("publish_guide", 409, task=task, target="changed")
        self.action("publish_guide", 409, self.project, task=task, target=preview["target"])
        for _ in range(2):
            self.assertEqual(self.action("publish_guide", task=task, target=preview["target"])["state"], "assigned")
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        self.commit_drain()
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        class FailRead(pub.Publisher):
            def read_guide(self, ref, oid):
                raise ValueError("lost readback")
        self.assertEqual(self.deliver(FailRead), "pending")
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        self.assertEqual(reconcile(), [])
        job = self.control("next")
        self.assertEqual(job["state"], "sending")
        for fields in [{}, {"readme_sha256":"0"*64}]:
            self.control("finish", denied=True, task=task, oid=job["oid"], outcome="published", **fields)
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")
        class ReadOnly(pub.Publisher):
            def create(self, *args):
                raise AssertionError("repeated push")
        if merge:
            self.assertEqual(self.deliver(ReadOnly), "merge_queued")
            self.assertEqual(inbox("completion", **ref)["state"], "waiting")
            self.assertEqual(reconcile(), [])
            self.assertEqual(self.deliver(), "merged")
        else:
            self.assertEqual(self.deliver(ReadOnly), "published")
        self.assertEqual(reconcile(), ["completed"])
        self.assertEqual(reconcile(), ["completed"])
        self.assertEqual(issue["state"], "closed")
        self.assertEqual(inbox("completion", **ref)["state"], "completed")
        self.assertEqual(self.action("publish_guide", task=task, target=preview["target"])["state"], "merged" if merge else "published")
        self.assertEqual(self.deliver(), "idle")
        with sqlite3.connect(self.root/"projects.db") as db:
            original, = db.execute("SELECT guide FROM local_result").fetchone()
            db.execute("UPDATE local_result SET guide='edited'")
            db.commit()
            self.assertEqual(inbox("completion", **ref)["state"], "waiting")
            db.execute("UPDATE local_result SET guide=?", (original,))
            db.commit()
        self.assertEqual(inbox("completion", **ref)["state"], "completed")
        self.git("commit", "--allow-empty", "-qm", "new base")
        self.assertEqual(inbox("completion", **ref)["state"], "waiting")

    def control(self, op, admin=False, denied=False, **fields):
        tail = ["--publication-admin", self.project] if admin else [
            "--publication-control", self.project, self.child]
        result = subprocess.run([self.projects_binary(), *tail], cwd=self.root, env={},
            input=json.dumps(pub.frame(self.config, op, **fields)), text=True, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, int(denied))
        if not denied:
            return json.loads(result.stdout)

    def link_guide(self, visibility="private"):
        self.remote = self.base/"remote.git"
        self.git("init", "--bare", "--template=", "--initial-branch=main", str(self.remote))
        subprocess.run([pub.GIT, "-c", "core.hooksPath=/dev/null", "push", "-q", str(self.remote),
                        "HEAD:refs/heads/main"], cwd=self.checkout, timeout=10, check=True,
                       env={"GIT_CONFIG_NOSYSTEM":"1", "GIT_CONFIG_GLOBAL":"/dev/null", "GIT_ALLOW_PROTOCOL":"file"})
        self.config = dict(repository="example/reading", project=self.child,
                           base=self.git("rev-parse", "HEAD"), app_id=10,
                           installation_id=20, repository_id=30, visibility=visibility)
        self.control("link", admin=True, repository=self.config["repository"])

    def deliver(self, impl=pub.Publisher):
        def rpc(frame):
            action = dict(frame["action"])
            return self.control(action.pop("op"), **action)
        with tempfile.TemporaryDirectory(dir=self.base) as tmp:
            return pub.deliver(self.config, rpc, lambda: impl(
                Path(tmp), self.remote.as_uri(), {"GIT_ALLOW_PROTOCOL":"file"}))

    def auto(self, visibility="private", mandatory=False):
        args = self.documentation(not mandatory)
        self.link_guide(visibility)
        plan = self.action("build_tasks", **args)
        self.assertEqual(plan["github"], self.config["repository"])
        self.assertNotEqual(plan["target"], plan["publish_target"])
        job = self.action("build_tasks", target=plan["publish_target"], **args)
        self.commit_drain()
        return job["task"]

    def automatic(self):
        task = self.auto()
        job = self.control("next")
        self.assertTrue(job["guide"])
        self.assertEqual(list(job["payload"]["files"]), ["README.md"])
        self.assertEqual(self.deliver(), "published")
        local = self.git("rev-parse", "atomos-"+task)
        self.assertEqual(self.git("--git-dir="+str(self.remote), "rev-parse", "atomos-"+task), local)
        self.assertEqual(self.git("diff", "--name-only", "HEAD", local), "README.md")
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        self.assertFalse((self.checkout/"README.md").exists())
        self.assertEqual(self.page()["progress"]["local_result"]["delivery"]["state"], "published")
        self.assertTrue(any("https://github.com/example/reading/commit/"+local in r.get("text","")
                            for r in self.page()["events"]))
        self.commit_drain()
        self.assertEqual(self.deliver(), "idle")

    def start_merge(self):
        args = self.documentation()
        self.link_guide()
        prior = self.action("build_tasks", **args)
        self.control("configure_merge", denied=True, branch="main")
        for bad in ("", "bad..ref", "-x", "feature/.a", "a.lock", "HEAD~1"):
            self.control("configure_merge", admin=True, denied=True, branch=bad)
        self.control("configure_merge", admin=True, branch="main")
        self.action("build_tasks", 409, target=prior["publish_target"], **args)
        plan = self.action("build_tasks", **args)
        self.assertEqual(plan["auto_merge"], "main")
        task = self.action("build_tasks", target=plan["publish_target"], **args)["task"]
        self.control("configure_merge", admin=True, denied=True, branch=None)
        self.commit_drain()
        self.assertEqual(self.deliver(), "merge_queued")
        job = self.control("next")
        self.assertEqual(job["branch"], "main")
        self.assertEqual(job["task"], task)
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), self.config["base"])
        return job

    def remote_git(self, *args):
        return self.git("--git-dir=" + str(self.remote), *args)

    def fast_forward(self):
        job = self.start_merge()
        self.assertEqual(self.deliver(), "merged")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), job["oid"])
        self.assertEqual(self.remote_git("rev-parse", "atomos-" + job["task"]), job["oid"])
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        self.assertEqual(self.page()["progress"]["local_result"]["delivery"]["default_tip"], job["oid"])
        self.assertEqual(self.deliver(), "idle")
        self.control("configure_merge", admin=True, branch=None)
        self.assertNotIn("auto_merge", self.page()["progress"]["github"])

    def external_merge(self):
        task = self.auto()
        job = self.control("next")
        self.assertEqual(self.deliver(), "published")
        self.control("configure_merge", admin=True, branch="main")
        self.assertEqual(self.deliver(), "idle")
        oid = job["oid"]
        merged = self.remote_git("commit-tree", oid+"^{tree}", "-p", self.config["base"], "-p", oid, "-m", "Reviewed")
        self.remote_git("update-ref", "refs/heads/main", merged)
        self.remote_git("update-ref", "-d", "refs/heads/atomos-"+task)
        self.control("check_default", admin=True, task=task, oid=oid, branch="main")
        self.control("claim_merge", denied=True, task=task, oid=oid)
        class ReadOnly(pub.Publisher):
            def advance(self, *args):
                raise AssertionError("unexpected update")
        self.assertEqual(self.deliver(ReadOnly), "merged")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), merged)
        self.assertEqual(self.action("inspect", offset=0)["commit"], merged)
        self.assertEqual(self.git("rev-parse", "refs/atomos/bases/"+merged), merged)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        self.assertEqual(self.git("rev-parse", merged+"^{tree}"), self.git("rev-parse", oid+"^{tree}"))
        self.assertEqual(self.control("next")["state"], "idle")
        # Reproduce the upgrade boundary using a previous verified receipt.
        # Clearing enrollment preserves the task, history and immutable refs.
        raw = self.remote_git("cat-file", "commit", merged) + "\n"
        self.control("configure_merge", admin=True, branch=None)
        self.control("configure_merge", admin=True, branch="main")
        self.assertNotIn("synced_tip", self.page()["progress"]["github"])
        self.control("sync_default", denied=True, task=task, tip=merged, envelope=raw)
        for tip, data in [(oid, None), (merged, raw+"!"), (merged, raw.replace("parent "+oid, "parent "+merged)), (merged, "x"*4097)]:
            self.control("sync_default", admin=True, denied=True, task=task, tip=tip, envelope=data)
        self.assertEqual(self.control("sync_default", admin=True, task=task, tip=merged, envelope=raw),
                         {"state":"synchronized", "tip":merged})
        self.control("sync_default", admin=True, denied=True, task=task, tip=merged, envelope=raw)
        self.assertEqual(self.action("inspect", offset=0)["commit"], merged)
        self.assertEqual(self.control("next")["state"], "idle")

    def interrupted(self):
        job = self.start_merge()
        class Lost(pub.Publisher):
            def verify_default(self, *args):
                raise OSError("lost connection")
        self.assertEqual(self.deliver(Lost), "pending")
        self.assertEqual(self.control("next")["state"], "merging")
        self.control("revoke", admin=True, denied=True)
        class ReadOnly(pub.Publisher):
            def advance(self, *args):
                raise AssertionError("repeated update")
        self.assertEqual(self.deliver(ReadOnly), "merged")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), job["oid"])

    def default_changed(self):
        job = self.start_merge()
        self.remote_git("update-ref", "refs/heads/other", self.config["base"])
        self.remote_git("symbolic-ref", "HEAD", "refs/heads/other")
        self.assertEqual(self.deliver(), "merge_held")
        self.assertEqual(self.remote_git("rev-parse", "main"), self.config["base"])

    def wrong_tree(self):
        job = self.start_merge()
        base, oid = self.config["base"], job["oid"]
        merged = self.remote_git("commit-tree", base+"^{tree}", "-p", base, "-p", oid, "-m", "Different tree")
        self.remote_git("update-ref", "refs/heads/main", merged)
        self.assertEqual(self.deliver(), "merge_held")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), merged)

    def task_changed(self):
        job = self.start_merge()
        self.remote_git("update-ref", "refs/heads/atomos-"+job["task"], self.config["base"])
        self.assertEqual(self.deliver(), "merge_held")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), self.config["base"])

    def race(self):
        job = self.start_merge()
        base = self.config["base"]
        moved = self.remote_git("commit-tree", base+"^{tree}", "-p", base, "-m", "Concurrent")
        def move():
            self.remote_git("update-ref", "refs/heads/main", moved, base)
        class Concurrent(pub.Publisher):
            def git(self, *args, **kwargs):
                if args[0] == "push":
                    move()
                return super().git(*args, **kwargs)
        self.assertEqual(self.deliver(Concurrent), "merge_held")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), moved)
        self.assertEqual(self.remote_git("rev-parse", "atomos-"+job["task"]), job["oid"])

    def refusal(self):
        self.start_merge()
        class Reject(pub.Publisher):
            def advance(self, *args):
                raise ValueError("protected")
        self.assertEqual(self.deliver(Reject), "merge_held")
        self.assertEqual(self.deliver(), "idle")
        self.assertEqual(self.remote_git("rev-parse", "HEAD"), self.config["base"])

    def changed_head(self):
        task = self.auto()
        self.git("--git-dir="+str(self.remote), "update-ref", "refs/heads/main", self.git("rev-parse", "HEAD^"))
        self.assertEqual(self.deliver(), "held")
        self.assertEqual(self.git("--git-dir="+str(self.remote), "branch", "--list", "atomos-*"), "")
        self.assertEqual(self.action("publish_guide", task=task)["state"], "held")

    def changed_scope(self):
        args = self.documentation()
        self.link_guide()
        plan = self.action("build_tasks", **args)
        self.control("revoke", admin=True)
        self.action("build_tasks", 409, target=plan["publish_target"], **args)
        task = self.run_plan(args)
        self.assertNotIn("delivery", self.page()["progress"]["local_result"])
        self.action("publish_guide", 409, task=task)

    def no_public(self):
        self.auto("public")
        self.assertEqual(self.deliver(), "held")
        self.assertEqual(self.git("--git-dir="+str(self.remote), "branch", "--list", "atomos-*"), "")

    def unresolved(self):
        self.auto(mandatory=True)
        self.assertEqual(self.deliver(), "idle")
        self.assertEqual(self.page()["progress"]["local_result"]["delivery"]["state"], "held")
        self.assertEqual(self.git("branch", "--list", "atomos-*"), "")

    def conflict(self):
        task = self.auto()
        ref = "refs/heads/atomos-"+task
        self.git("--git-dir="+str(self.remote), "update-ref", ref, self.config["base"])
        self.assertEqual(self.deliver(), "conflict")
        self.assertEqual(self.git("--git-dir="+str(self.remote), "rev-parse", ref), self.config["base"])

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
    suite = unittest.TestSuite(Local(name) for name in ("guide", "blocked", "drift", "files", "protected",
                                                    "alternative", "mandatory", "mixed", "storage", "literal", "inbox_verification", "merge_inbox", "race", "automatic", "unresolved", "no_public", "conflict", "fast_forward", "external_merge", "interrupted", "default_changed", "wrong_tree", "task_changed", "refusal", "changed_head", "changed_scope"))
    if os.environ.get("ATOMOS_PREVIOUS_PROJECTS"):
        suite.addTest(Local("legacy"))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
