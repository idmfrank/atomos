"""Disposable catalogs and real local Git remotes. Never load a live policy or key."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import github_publish as pub
Work = runpy.run_path(str(HERE.parent / "test-workspace-work.py"))["Work"]


class Publication(Work):
    def setUp(self):
        super().setUp()
        self.remote = self.base / "fixture.git"
        self.git("init", "--bare", "--template=", "--initial-branch=main", str(self.remote))
        self.config = dict(repository="example/assembly", project=self.child, base="empty",
                           app_id=10, installation_id=20, repository_id=30, visibility="private")
        self.commit_control("enable")

    def seed(self):
        self.git("commit", "--allow-empty", "-qm", "initial")
        self.config["base"] = self.git("rev-parse", "HEAD")
        subprocess.run([pub.GIT, "-c", "core.hooksPath=/dev/null", "push", "-q",
                        str(self.remote), "HEAD:refs/heads/main"], check=True,
                       cwd=self.checkout, timeout=10,
                       env={"GIT_CONFIG_NOSYSTEM":"1", "GIT_CONFIG_GLOBAL":"/dev/null",
                            "GIT_ALLOW_PROTOCOL":"file"})

    def rpc(self, frame, admin=False, denied=False):
        tail = ["--publication-admin", self.project] if admin else [
            "--publication-control", self.project, self.child]
        result = subprocess.run([self.projects_binary(), *tail], cwd=self.root, env={},
                                input=json.dumps(frame).encode(), capture_output=True, timeout=12)
        if denied:
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, b"")
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def link(self):
        frame = pub.frame(self.config, "link", repository=self.config["repository"])
        self.rpc(frame, denied=True)
        self.assertEqual(self.rpc(frame, admin=True)["state"], "linked")
        self.rpc(frame, admin=True, denied=True)

    def next(self):
        return self.rpc(pub.frame(self.config, "next"))

    def deliver(self, impl=pub.Publisher):
        with tempfile.TemporaryDirectory(dir=self.base) as tmp:
            return pub.deliver(self.config, self.rpc, lambda: impl(
                Path(tmp), self.remote.as_uri(), {"GIT_ALLOW_PROTOCOL": "file"}))

    def remote_oid(self, ref):
        return self.git("--git-dir=" + str(self.remote), "rev-parse", ref)

    def schedule(self):
        self.link()
        change, = self.publish_rules(self.score)
        task = self.commit_queue(change)
        self.commit_drain()
        self.assertEqual(self.next()["task"], task)
        return "atomos-" + task

    def checked_app(self, simulated=False, png=None):
        # Supply a disposable receipt on the private control channel. No provider or credentials.
        request = "Please prepare instructions on how to use the report list and explain the default sort order."
        plan = dict(objective="Report guide", assumptions=[], questions=["Which format?"],
                    tasks=[dict(source=request, action="Write a report guide.",
                                check="Explain the default sort order.", after=[])])
        answer = dict(sections=[dict(task=1, title="Report order", inputs=[],
                                    body="Open the list to see the latest reports first. Click Date to reverse the order.")])
        receipt = dict(source="c"*64, simulated=False, verified=False, outcome="answered",
                       input=23, output=59, plan=plan)
        ref = self.check_discussion(request, receipt, ["Plain text"], keep=True)
        args = self.action("outline", **ref)["build"]
        target = self.action("design_tasks", **args)["target"]
        task = self.action("design_tasks", **args, target=target)["task"]
        key = dict(project=self.child, task=task)
        scope = self.commit_control("disclosure", **key)
        self.commit_control("authorize", **key, serial=scope["serial"], simulated=simulated)
        self.commit_control("settle", **key, simulated=simulated, outcome="answered",
                            text=json.dumps(answer), input=30, output=12)
        self.commit_drain()
        import hashlib
        sha = lambda raw: hashlib.sha256(raw).hexdigest()
        branch = "atomos-" + task
        self.assertEqual(self.git("branch", "--list", branch).strip(), branch)
        step = self.action("task_queue", offset=0)["items"][0]
        self.assertEqual(step["state"], "planned")
        document = subprocess.check_output(["/usr/bin/git", "cat-file", "blob", branch+":brief/task-1.md"],
                                   cwd=self.checkout)
        html = "<!doctype html><title>Report</title>" + " " * 65500
        suite = "require('node:assert').ok(require('node:fs').readFileSync('index.html','utf8').includes('<title>Report</title>'))"
        row = dict(ordinal=1, document=sha(document), passed=1)
        frame = dict(project=self.child, source=int(step["plan"]), task=branch[7:],
                     commit=self.git("rev-parse",branch).strip(), html=html, suite=suite,
                     tested_html=sha(html.encode()), tested_suite=sha(suite.encode()), checks=[row])
        if png is not None:
            for bad, pin in ((png, "0"*64), (b"bad",sha(b"bad")), (png+b"private",sha(png+b"private"))):
                invalid = dict(frame, screenshot=dict(png_hex=bad.hex(), sha256=pin))
                rejected = subprocess.run([self.projects_binary(),"--checked-preview",self.project],
                    input=json.dumps(invalid),cwd=self.root,env={},text=True,capture_output=True,timeout=12)
                self.assertEqual(rejected.returncode,1)
            frame["screenshot"] = dict(png_hex=png.hex(), sha256=sha(png))
        result = subprocess.check_output([self.projects_binary(),"--checked-preview",self.project],
                                         input=json.dumps(frame), cwd=self.root, env={},
                                         text=True, timeout=12)
        return json.loads(result)["commit"]

    def test_publish_accepted_app(self):
        oid = self.checked_app()
        read = lambda: self.action("open_preview", commit=oid, part=0)
        self.assertNotIn("publish", read())
        self.link()
        self.assertEqual(self.next(), {"state":"idle"})
        offer = read()["publish"]
        self.assertEqual(offer["repository"], self.config["repository"])
        args = dict(commit=oid, decision="accepted", note="Keep feedback private.")
        self.action("review_preview", 409, **args)
        self.action("review_preview", 409, **args, publish="f"*64)
        args["publish"] = offer["target"]
        self.action("review_preview", 409, **dict(args, decision="changes"))
        self.sql("CREATE TRIGGER interrupt BEFORE INSERT ON github_delivery "
                 "BEGIN SELECT RAISE(ABORT,'fixture'); END")
        self.action("review_preview", 409, **args)
        self.sql("DROP TRIGGER interrupt")
        self.assertIsNone(read()["review"])
        self.assertEqual(self.next(), {"state":"idle"})
        saved = self.action("review_preview", **args)
        self.assertEqual(saved, self.action("review_preview", **args))
        self.assertNotIn("publish", read())
        delivery = lambda: self.page()["progress"]["preview"]["delivery"]
        self.assertEqual(delivery(), dict(repository=offer["repository"], state="queued"))
        job = self.channel_next()
        self.assertTrue(job["application"])
        self.assertEqual(job["oid"], oid)
        self.assertNotIn(args["note"], json.dumps(job))
        self.assertEqual(set(job["payload"]["files"]), {"index.html", "tests.cjs", "README.md",
                         "brief/task-1.md", "brief/openspec/specs/task-1/spec.md"})
        self.assertEqual(self.deliver(), "published")
        self.assertEqual(delivery()["state"], "published")
        self.assertEqual(self.remote_oid(offer["branch"]), oid)
        self.assertEqual(saved, self.action("review_preview", **args))
        self.assertEqual(self.deliver(), "idle")

    def test_publish_screenshot(self):
        import zlib
        def chunk(kind, body):
            return (len(body).to_bytes(4, "big") + kind + body
                    + zlib.crc32(kind+body).to_bytes(4, "big"))
        raw = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", bytes.fromhex("00000001000000010802000000"))
               + chunk(b"IDAT", zlib.compress(b"\0\x10\x20\x30")) + chunk(b"IEND", b""))
        self.link()
        oid = self.checked_app(png=raw)
        offer = self.action("open_preview", commit=oid, part=0)["publish"]
        self.assertTrue(offer["screenshot"])
        self.assertIn("](preview.png)", self.git("show",oid+":README.md"))
        self.action("review_preview", commit=oid, decision="accepted", note="", publish=offer["target"])
        self.assertEqual(self.deliver(), "published")
        self.assertEqual(subprocess.check_output(["/usr/bin/git", "--git-dir="+str(self.remote),
            "cat-file","blob",oid+":preview.png"]),raw)

    def test_publish_owner_readme(self):
        (self.checkout/"README.md").write_text("Owner documentation")
        self.git("add","README.md")
        self.seed()
        branch = self.schedule()
        self.assertEqual(self.git("show",branch+":README.md"), "Owner documentation")
        self.assertNotIn("README.md",self.next()["payload"]["files"])
        self.assertEqual(self.deliver(),"published")

    def test_publish_app_drift(self):
        self.link()
        oid = self.checked_app()
        offer = self.action("open_preview", commit=oid, part=0)["publish"]
        self.action("review_preview", commit=oid, decision="accepted", note="", publish=offer["target"])
        job = self.next()
        self.git("update-ref", "-d", "refs/heads/atomos-" + job["payload"]["preview"], oid)
        self.rpc(pub.frame(self.config,"claim",task=job["task"],oid=oid),denied=True)
        self.assertEqual(pub.deliver(self.config, self.rpc, lambda: self.fail("network")), "held")

    def test_publish_app_private_only(self):
        self.config["visibility"] = "public"
        self.link()
        oid = self.checked_app()
        offer = self.action("open_preview", commit=oid, part=0)["publish"]
        self.action("review_preview", commit=oid, decision="accepted", note="", publish=offer["target"])
        self.assertEqual(pub.deliver(self.config, self.rpc, lambda: self.fail("network")), "held")

    def test_publish_app_no_backfill(self):
        self.assertFalse(self.page()["progress"]["github_linked"])
        oid = self.checked_app()
        doc = self.git("show", oid+":README.md")
        self.assertIn("Write a report guide.", doc)
        self.assertIn("brief/openspec/specs/task-1/spec.md", doc)
        self.assertNotIn("preview.png", doc)
        self.assertNotIn("Plain text", doc)
        self.action("review_preview", commit=oid, decision="accepted", note="")
        self.link()
        self.assertNotIn("publish", self.action("open_preview", commit=oid, part=0))
        self.assertNotIn("delivery", self.page()["progress"]["preview"])
        self.assertEqual(self.next(), {"state":"idle"})

    def test_publish_changes_stay_local(self):
        self.link()
        oid = self.checked_app()
        review = self.action("open_preview", commit=oid, part=0)
        self.assertIn("publish", review)
        self.action("review_preview", commit=oid, decision="changes", note="Add an example.")
        self.assertEqual(self.next(), {"state":"idle"})
        self.assertNotIn("delivery", self.page()["progress"]["preview"])

    def test_publish_simulated_app_stays_local(self):
        self.link()
        oid = self.checked_app(simulated=True)
        self.assertNotIn("publish", self.action("open_preview", commit=oid, part=0))
        self.action("review_preview", commit=oid, decision="accepted", note="")
        self.assertEqual(self.next(), {"state":"idle"})

    def test_publish_owner_link(self):
        self.seed()
        conf=self.config
        offer=pub.frame(conf,"offer",repository=conf["repository"],base=conf["base"])
        self.rpc(offer,denied=True)
        self.rpc(offer,admin=True)
        self.assertFalse(self.page()["progress"]["github_linked"])
        offered=self.page()["progress"]["github"]
        self.assertEqual(offered["repository"],conf["repository"])
        self.assertNotIn("policy",offered)
        ticket=offered["ticket"]
        self.action("link_github",409,self.project,ticket=ticket)
        self.action("link_github",409,ticket=ticket,repository="example/other")
        self.rpc(pub.frame(conf,"withdraw"),admin=True)
        self.action("link_github",409,ticket=ticket)
        self.rpc(offer,admin=True)
        self.action("link_github",409,ticket=ticket)
        new=self.page()["progress"]["github"]["ticket"]
        self.action("link_github",ticket=new)
        self.assertEqual(self.page()["progress"]["github"],dict(linked=True,repository=conf["repository"]))
        self.action("link_github",409,ticket=new)
        self.assertEqual(self.next(),{"state":"idle"})
        self.assertEqual(self.remote_oid("main"),conf["base"])

    def test_publish_offer_base_drift(self):
        self.rpc(pub.frame(self.config,"offer",repository=self.config["repository"],base="empty"),admin=True)
        ticket=self.page()["progress"]["github"]["ticket"]
        self.git("commit","--allow-empty","-qm","changed")
        self.action("link_github",409,ticket=ticket)
        self.assertFalse(self.page()["progress"]["github_linked"])

    def test_publish_planned_rule(self):
        self.seed()
        self.link()
        question, args = self.outline("Build a score calculator.", 710)
        self.assertEqual(question["field"], "when")
        note = self.action("answer", key="d" * 32, field=question["field"],
                           text="Double the input, then add one.", **args)
        args = dict(source=note["cursor"], source_revision=note["revision"])
        outline = self.action("outline", **args)
        self.assertEqual(outline["route"], "local")
        self.assertTrue(outline["generated"])
        draft = outline["draft"]
        self.assertEqual(draft["requirement"], "numbers multiply by 2 then add 1")
        self.assertEqual(draft["then"], "outputs -19, 1, 21")
        change = "b" * 32
        self.action("save", change=change, expected=0, draft=draft, **args)
        review = self.action("review", change=change)
        self.assertEqual(review["files"]["tasks.md"], outline["tasks"])
        self.assertEqual(len(review["files"]), 4)
        self.action("assign", change=change, target=review["target"])
        self.commit_drain()
        self.assertEqual(self.next(), {"state":"idle"})
        self.assertTrue(self.action("commit_plan",change=change)["local"])
        task = self.commit_queue(change)
        self.commit_drain()
        self.assertEqual(self.deliver(), "published")
        ref = "atomos-" + task
        self.assertEqual(self.remote_oid(ref), self.git("rev-parse",ref))
        self.assertEqual(self.remote_oid("main"),self.config["base"])
        self.assertEqual(self.next(), {"state":"idle"})
        events = [e for e in self.page()["events"] if e.get("task")==task]
        self.assertTrue(any("8 tests passed" in e["text"] for e in events))
        self.assertFalse(any(e["actor"]=="codex" for e in events))

    def continued(self):
        self.seed()
        self.link()
        self.rpc(pub.frame(self.config, "configure_merge", branch="main"), admin=True)
        first, second = self.publish_rules(self.score, ("more", "numbers add 2", "1, 2", "3, 4"))
        stale = self.action("commit_plan", change=second)
        task = self.commit_queue(first)
        self.commit_drain()
        self.assertEqual(self.deliver(), "merge_queued")
        self.assertEqual(self.deliver(), "merged")
        oid = self.remote_oid("main")
        self.assertEqual(self.page()["progress"]["github"]["synced_tip"], oid)
        self.assertEqual(self.action("inspect", offset=0)["commit"], oid)
        self.assertEqual(self.action("commit_plan", change=first)["commit"], oid)
        self.action("commit_assign", 409, change=second, target=stale["target"])
        self.assertEqual(self.action("commit_plan", change=second)["base"], oid)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        return second, oid

    def test_publish_continue(self):
        second, oid = self.continued()
        path = self.checkout / "notes.txt"
        path.write_text("Owner draft")
        task = self.commit_queue(second)
        self.commit_drain()
        job = self.next()
        self.assertEqual(job["payload"]["base"], oid)
        self.assertEqual(job["payload"]["synced_branch"], "main")
        self.assertEqual(self.deliver(), "merge_queued")
        self.assertEqual(self.deliver(), "merged")
        self.assertEqual(self.deliver(), "idle")
        tip = self.remote_oid("main")
        self.assertEqual(tip, self.git("rev-parse", "atomos-" + task))
        self.assertEqual(self.remote_oid("main^"), oid)
        for name in ("README.md", "rule_score/tests.py"):
            self.assertEqual(self.remote_oid("main:" + name), self.git("rev-parse", oid + ":" + name))
        self.assertEqual(self.action("inspect", offset=0)["commit"], tip)
        self.action("read", 409, commit=oid, path="README.md")
        self.assertIn("score", self.action("read", commit=tip, path="README.md")["content"].lower())
        self.assertEqual(path.read_text(), "Owner draft")
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        self.assertEqual(self.git("ls-files"), "")
        self.rpc(pub.frame(self.config, "configure_merge", branch="main"), admin=True)
        self.assertEqual(self.page()["progress"]["github"]["synced_tip"], tip)
        self.rpc(pub.frame(self.config, "revoke"), admin=True)
        self.assertEqual(self.action("inspect", offset=0)["commit"], self.config["base"])

    def test_publish_continue_to_application(self):
        _, prior = self.continued()
        oid = self.checked_app()
        self.assertEqual(self.git("rev-parse", oid+"^"), prior)
        review = self.action("open_preview", commit=oid, part=0)["publish"]
        self.action("review_preview", commit=oid, decision="accepted", note="", publish=review["target"])
        self.assertEqual(self.deliver(), "merge_queued")
        self.assertEqual(self.deliver(), "merged")
        self.assertEqual(self.remote_oid("main"), oid)
        self.assertEqual(self.remote_oid("main:README.md"), self.git("rev-parse", prior+":README.md"))
        self.assertEqual(self.page()["progress"]["github"]["synced_tip"], oid)

    def test_publish_continue_to_inspection(self):
        _, prior = self.continued()
        steps = ["Inspect the repository structure.", "Check if README.md exists."]
        request = " ".join(steps)
        plan = dict(objective="Review the repository", assumptions=[], questions=[],
                    tasks=[dict(source=text, action=text, check="Report what is tracked.", after=[])
                           for text in steps])
        receipt = dict(source="b"*64, simulated=False, verified=False, outcome="answered",
                       input=19, output=51, plan=plan)
        ref = self.check_discussion(request, receipt, [], keep=True)
        args = self.action("outline", **ref)["build"]
        preview = self.action("build_tasks", **args)
        self.assertEqual(preview["base"], prior)
        self.assertEqual(preview["authorized_requests"], 0)
        task = self.action("build_tasks", target=preview["target"], **args)["task"]
        self.commit_drain()
        logs = [e["text"] for e in self.page()["events"] if e.get("task")==task]
        self.assertTrue(any(prior[:12] in text and "7 tracked files" in text for text in logs))
        self.assertEqual(self.deliver(), "idle")

    def test_publish_continue_diverged(self):
        second, oid = self.continued()
        task = self.commit_queue(second)
        self.commit_drain()
        self.git("--git-dir=" + str(self.remote), "update-ref", "refs/heads/main", self.config["base"], oid)
        self.assertEqual(self.deliver(), "held")
        self.assertEqual(self.remote_oid("main"), self.config["base"])
        self.assertEqual(self.git("--git-dir="+str(self.remote), "branch", "--list", "atomos-"+task), "")

    def test_publish_continue_invalid_pin(self):
        second, oid = self.continued()
        self.git("update-ref", "refs/atomos/bases/"+oid, self.config["base"], oid)
        self.action("commit_plan", 409, change=second)
        self.action("inspect", 409, offset=0)
        self.assertEqual(self.remote_oid("main"), oid)

    def test_publish_merge_rule(self):
        self.seed()
        self.link()
        self.rpc(pub.frame(self.config, "configure_merge", branch="main"), admin=True)
        change, = self.publish_rules(self.score)
        task = self.commit_queue(change)
        self.commit_drain()
        self.assertEqual(self.deliver(), "merge_queued")
        self.assertEqual(self.deliver(), "merged")
        self.assertEqual(self.remote_oid("main"), self.git("rev-parse", "atomos-"+task))
        self.assertEqual(self.next(), {"state":"idle"})

    def test_publish_merge_application(self):
        self.seed()
        oid = self.checked_app()
        self.link()
        read = lambda: self.action("open_preview", commit=oid, part=0)["publish"]
        old = read()
        self.rpc(pub.frame(self.config, "configure_merge", branch="main"), admin=True)
        args = dict(commit=oid, decision="accepted", note="")
        self.action("review_preview", 409, publish=old["target"], **args)
        offer = read()
        self.assertEqual(offer["auto_merge"], "main")
        self.action("review_preview", publish=offer["target"], **args)
        self.assertEqual(self.deliver(), "merge_queued")
        self.assertEqual(self.deliver(), "merged")
        self.assertEqual(self.remote_oid("main"), oid)
        self.assertEqual(self.page()["progress"]["preview"]["delivery"]["default_tip"], oid)

    def test_publish_exact(self):
        self.seed()
        self.link()
        score, bad = self.publish_rules(self.score, ("wrong", "numbers add 2", "1, 2", "3, 5"))
        (self.checkout / "unrelated.txt").write_text("Unrelated private content")
        self.git("add", "unrelated.txt")
        index = self.git("write-tree")
        ref = "atomos-" + self.commit_queue(score)
        self.commit_queue(bad)
        self.commit_drain()
        self.assertEqual(self.action("commit_plan", change=bad)["state"], "failed")
        self.rpc(pub.frame(dict(self.config, repository_id=31), "next"), denied=True)
        self.rpc(pub.frame(dict(self.config, project=self.project), "next"), denied=True)
        self.assertEqual(self.deliver(), "published")
        self.assertEqual(self.next(), {"state": "idle"})
        self.assertEqual(self.remote_oid(ref), self.git("rev-parse", ref))
        self.assertEqual(self.remote_oid("main"), self.config["base"])
        self.assertEqual(self.git("write-tree"), index)
        self.assertEqual(len(self.git("ls-tree", "-r", "--name-only", ref).splitlines()), 7)
        self.assertIn("OpenSpec", self.git("show", ref+":README.md"))
        self.assertEqual(self.git("rev-parse", "HEAD"), self.config["base"])
        self.assertTrue(any("https://github.com/example/assembly/commit/" in e.get("text", "")
                            for e in self.page()["events"]))
        self.assertEqual(pub.deliver(self.config, self.rpc, lambda: self.fail("unexpected connection")), "idle")

    def test_publish_recover(self):
        ref = self.schedule()

        class Interrupted(pub.Publisher):
            def create(self, name, oid):
                super().create(name, oid)
                raise InterruptedErrorForTest()

        class InterruptedErrorForTest(Exception):
            pass

        with self.assertRaises(InterruptedErrorForTest):
            self.deliver(Interrupted)
        self.assertEqual(self.next()["state"], "sending")
        self.rpc(pub.frame(self.config, "revoke"), admin=True, denied=True)
        self.assertEqual(self.deliver(Interrupted), "published")
        self.assertEqual(self.remote_oid(ref), self.git("rev-parse", ref))

    def test_publish_conflict(self):
        self.seed()
        ref = self.schedule()
        case = self

        class RacingWriter(pub.Publisher):
            def create(self, name, oid):
                # The competing branch is an ancestor. An ordinary push would overwrite it.
                case.git("--git-dir=" + str(case.remote), "update-ref", name, case.config["base"])
                super().create(name, oid)

        self.assertEqual(self.deliver(RacingWriter), "conflict")
        self.assertEqual(self.remote_oid(ref), self.config["base"])
        self.assertEqual(self.next()["state"], "idle")

    def test_publish_ambiguous(self):
        self.schedule()

        class Lost(pub.Publisher):
            def create(self, ref, oid):
                raise OSError()

        self.assertEqual(self.deliver(Lost), "unknown")
        self.assertEqual(self.next()["state"], "idle")
        self.assertEqual(self.git("--git-dir=" + str(self.remote), "branch", "--list"), "")

    def test_publish_trash(self):
        self.link()
        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
        self.assertTrue(self.chat(delete)["deleted"])
        next_frame = pub.frame(self.config, "next")
        invalid = dict(task="c"*64, oid="f"*40)
        for phase in ("trashed", "restored"):
            if phase == "restored":
                self.assertFalse(self.chat(dict(delete, kind="restore_project", expected=1))["deleted"])
                self.assertFalse(self.page()["progress"]["github_linked"])
            for _ in range(2):
                self.assertEqual(pub.deliver(self.config, self.rpc, lambda: self.fail("network")), "idle")
            self.rpc(dict(next_frame, policy="0"*64), denied=True)
            self.rpc(dict(next_frame, project=self.project), denied=True)
            self.rpc(pub.frame(self.config, "claim", **invalid), denied=True)
            self.rpc(pub.frame(self.config, "finish", **invalid, outcome="published"), denied=True)
        self.assertEqual(self.git("--git-dir="+str(self.remote), "branch", "--list"), "")
        # A restored project requires a fresh binding, even for the same policy.
        self.rpc(pub.frame(self.config, "revoke"), admin=True)
        self.rpc(next_frame, denied=True)
        ref = self.schedule()
        self.assertEqual(self.deliver(), "published")
        self.assertEqual(self.remote_oid(ref), self.git("rev-parse", ref))

    def test_publish_trash_pending(self):
        self.schedule()
        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
        self.chat(delete, 409)
        job = self.next()
        key = dict(task=job["task"], oid=job["oid"])
        self.assertEqual(self.rpc(pub.frame(self.config,"claim",**key))["state"], "sending")
        self.chat(delete, 409)
        self.assertEqual(self.next()["state"], "sending")
        self.assertEqual(self.deliver(), "unknown")
        self.assertTrue(self.chat(delete)["deleted"])
        self.assertEqual(self.next(), {"state":"idle"})
        self.assertEqual(self.git("--git-dir="+str(self.remote), "branch", "--list"), "")

    def test_publish_revocation(self):
        self.schedule()
        self.rpc(pub.frame(self.config, "revoke"), admin=True)
        self.link()
        self.assertEqual(self.next()["state"], "idle")

    def test_publish_changed(self):
        self.seed()
        ref = self.schedule()
        self.git("update-ref", "refs/heads/" + ref, self.config["base"])
        self.assertEqual(pub.deliver(self.config, self.rpc, lambda: self.fail("network")), "held")
        self.assertEqual(self.next()["state"], "idle")

    def test_publish_scope(self):
        change, square = self.publish_rules(self.score, self.square)
        self.commit_queue(change)
        stale = self.action("commit_plan", change=square)
        self.link()
        self.action("commit_assign", 409, change=square, target=stale["target"])
        self.assertEqual(self.action("commit_plan", change=square)["github"], self.config["repository"])
        other = self.commit_queue(square)
        self.commit_drain()
        self.commit_control("claim", project=self.child, task=other)
        self.commit_control("answer", project=self.child, task=other,
                            text=json.dumps(dict(analysis="multiply", expression="value * value")))
        self.commit_drain()
        self.assertEqual(self.action("commit_plan", change=square)["state"], "committed")
        self.assertEqual(self.next()["state"], "idle")

    def test_publish_channel(self):
        self.link()
        self.assertEqual(self.channel_next(), {"state":"idle"})

    def channel_next(self):
        import socket
        from concurrent.futures import ThreadPoolExecutor
        endpoint = self.base / "catalog.sock"
        with socket.socket(socket.AF_UNIX) as s, ThreadPoolExecutor(1) as executor:
            s.bind(str(endpoint))
            s.listen(1)
            s.settimeout(5)
            def once():
                stream, _ = s.accept()
                with stream:
                    subprocess.run([self.projects_binary(), "--publication-control", self.project, self.child],
                                   cwd=self.root, env={}, stdin=stream, stdout=stream, timeout=8, check=True)
            server = executor.submit(once)
            reply = pub.channel(endpoint, pub.frame(self.config, "next"))
            server.result()
            return reply

    def test_publish_wrong_base(self):
        self.seed()
        self.config["base"] = "a" * 40
        self.schedule()
        self.assertEqual(self.deliver(), "held")
        self.assertEqual(self.git("--git-dir=" + str(self.remote), "for-each-ref",
                                  "--format=%(refname)"), "refs/heads/main")

    def test_publish_live_receipt(self):
        # Exercise the live receipt discriminator with synthetic control frames only.
        self.link()
        change, = self.publish_rules(self.square)
        task = self.commit_queue(change)
        self.commit_drain()
        key = dict(project=self.child, task=task)
        info = self.commit_control("disclosure", **key)
        self.commit_control("authorize", **key, simulated=False, serial=info["serial"])
        self.commit_control("settle", **key, simulated=False, outcome="answered", input=10, output=5,
                            text=json.dumps(dict(analysis="multiply", expression="value * value")))
        self.commit_drain()
        self.assertEqual(self.deliver(), "published")
        self.assertEqual(self.remote_oid("atomos-"+task), self.git("rev-parse","atomos-"+task))

    def test_publish_policy(self):
        for bad in ["a/b.git", "../other", "foo/bar/baz", "ssh://example.invalid/path",
                    "a/-unsafe", "x/y\n", "a/b;date"]:
            with self.assertRaises(ValueError):
                pub.policy(dict(self.config, repository=bad))
        with self.assertRaises(ValueError):
            pub.policy(dict(self.config, host="other.invalid"))
        for invalid in [dict(app_id=True), dict(installation_id=-1), dict(repository_id="30"),
                        dict(visibility="internal"), dict(base="main")]:
            with self.assertRaises(ValueError):
                pub.policy(dict(self.config, **invalid))

    def test_publish_app(self):
        from datetime import datetime, timedelta, timezone
        from unittest.mock import patch
        import base64
        secret = self.base / "disposable.pem"
        subprocess.run(["/usr/bin/openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt",
                        "rsa_keygen_bits:2048", "-out", secret], check=True, timeout=10,
                       stderr=subprocess.DEVNULL, env={})
        request = {"policy": pub.policy(self.config)}
        perms = dict(contents="write", metadata="read")
        installation = dict(id=20, app_id=10, account=dict(login="example"), permissions=perms,
                            repository_selection="selected", suspended_at=None)
        repo = dict(id=30, full_name="example/assembly", visibility="private", archived=False, disabled=False)
        token = "fixture_" + "x"*30
        expires = datetime.now(timezone.utc) + timedelta(hours=1)
        grant = dict(token=token, permissions=perms, expires_at=expires.isoformat(), repositories=[repo])
        listing = dict(total_count=1, repositories=[repo])
        with patch.object(pub, "api", side_effect=[installation, grant, listing]) as api:
            self.assertEqual(pub.issue(self.config, request, secret), dict(token=token))
            first, second, third = api.call_args_list
            self.assertEqual(first.args[0], "/app/installations/20")
            header, claims, signature = first.args[1].split(".")
            self.assertEqual(json.loads(base64.urlsafe_b64decode(header+"=="))["alg"], "RS256")
            self.assertEqual(json.loads(base64.urlsafe_b64decode(claims+"=="))["iss"], "10")
            self.assertTrue(signature)
            self.assertEqual(second.args, ("/app/installations/20/access_tokens", first.args[1],
                             {"repository_ids":[30], "permissions":{"contents":"write"}}))
            self.assertEqual(third.args, ("/installation/repositories?per_page=2", token))
        expanded = dict(perms, issues="read", pull_requests="write")
        shared = dict(installation, permissions=expanded, target_type="User", account=dict(login="example", id=9))
        work = dict(self.config, owner_id=9, drafts=True)
        with patch.object(pub, "app_jwt", return_value="fixture"), patch.object(pub, "api") as api:
            api.side_effect = [shared]
            with self.assertRaises(ValueError):
                pub.issue(self.config, request, secret)
            api.side_effect = [shared, grant, listing]
            self.assertEqual(pub.issue(self.config, request, secret, shared=True), dict(token=token))
            self.assertEqual(api.call_args_list[-2].args[2], {"repository_ids":[30], "permissions":{"contents":"write"}})
            api.side_effect = [shared, dict(grant, permissions=expanded)]
            with self.assertRaises(ValueError):
                pub.issue(self.config, request, secret, shared=True)
            for intent, level in (("read","read"), ("draft","write")):
                requested = dict(contents=level, pull_requests=level, issues="read")
                api.side_effect = [shared, dict(grant,permissions=requested), listing]
                self.assertEqual(pub.issue_work(work, dict(intent=intent), secret), dict(token=token))
                self.assertEqual(api.call_args_list[-2].args[2], dict(repository_ids=[30], permissions=requested))
            for change in [dict(permissions=dict(expanded,administration="read")),
                           dict(permissions=dict(expanded,issues="write")),dict(account=dict(login="example",id=4))]:
                api.side_effect = [dict(shared,**change)]
                with self.assertRaises(ValueError):
                    pub.issue_work(work, dict(intent="read"), secret)
            for bad in (dict(intent="merge"),dict(intent="draft",repository_id=30)):
                with self.assertRaises(ValueError):
                    pub.issue_work(work, bad, secret)
            with self.assertRaises(ValueError):
                pub.issue_work(dict(work,drafts=False), dict(intent="draft"), secret)
        with patch.object(pub, "app_jwt", return_value="fixture"), patch.object(pub, "api") as api:
            with self.assertRaises(ValueError):
                pub.issue(self.config, dict(request, repository_id=31), secret)
            api.assert_not_called()
            for changes in [dict(repository_selection="all"), dict(suspended_at="now"),
                            dict(app_id=11), dict(id=21), dict(account=dict(login="other")),
                            dict(permissions=dict(perms, administration="read"))]:
                api.side_effect = [dict(installation, **changes)]
                with self.assertRaises(ValueError):
                    pub.issue(self.config, request, secret)
            for changes in [dict(permissions=dict(perms, workflows="write")),
                            dict(repositories=[repo, repo]), dict(token="a"*30+"\nheader"),
                            dict(expires_at=(expires-timedelta(hours=2)).isoformat())]:
                api.side_effect = [installation, dict(grant, **changes)]
                with self.assertRaises(ValueError):
                    pub.issue(self.config, request, secret)
            for changes in [dict(id=31), dict(full_name="example/moved"), dict(archived=True),
                            dict(visibility="public"), dict(disabled=True), None]:
                response = (dict(total_count=2, repositories=[repo, repo]) if changes is None
                            else dict(listing, repositories=[dict(repo, **changes)]))
                api.side_effect = [installation, grant, response]
                with self.assertRaises(ValueError):
                    pub.issue(self.config, request, secret)

    def test_publish_https(self):
        from unittest.mock import patch
        token = "fixture_" + "x"*30
        with tempfile.TemporaryDirectory(dir=self.base) as out:
            def issue(request):
                self.assertEqual(request, {"policy":pub.policy(self.config)})
                return {"token":token}
            url, env = pub.transport(self.config, Path(out), issue)
            self.assertEqual(url, "https://github.com/example/assembly.git")
            self.assertEqual(env["GIT_ALLOW_PROTOCOL"], "https")
            self.assertNotIn(token, str(env))
            self.assertEqual(Path(env["GIT_CONFIG_GLOBAL"]).stat().st_mode & 0o777, 0o600)
            git = pub.Publisher(Path(out), url, env)
            self.assertEqual(git.git("config", "--get", "http.followRedirects"), "false")
            self.assertEqual(git.git("config", "--get", "http.sslVerify"), "true")
            self.assertTrue(git.git("config", "--get-urlmatch", "http.extraheader", url + "/info/refs")
                            .startswith("Authorization: Basic "))
            for other in [url+".other", "https://other.invalid/example/assembly.git",
                          "https://github.com/example/else.git"]:
                with self.assertRaises(ValueError):
                    git.git("config", "--get-urlmatch", "http.extraheader", other)
        with patch("http.client.HTTPSConnection") as conn:
            conn.return_value.getresponse.return_value.status = 302
            with self.assertRaises(ValueError):
                pub.api("/app/installations/20", "fixture")
            self.assertEqual(conn.call_args.args[0], "api.github.com")
            conn.return_value.request.assert_called_once()

    def test_publish_unattended(self):
        self.seed()
        self.link()
        changes = self.publish_rules(self.score, ("more", "numbers add 2", "1, 2", "3, 4"))
        tasks = [self.commit_queue(change) for change in changes]
        self.commit_drain()
        for task in tasks:
            self.assertEqual(self.deliver(), "published")
            ref = "atomos-" + task
            self.assertEqual(self.remote_oid(ref), self.git("rev-parse", ref))
        self.assertEqual(self.next(), {"state":"idle"})
        self.assertEqual(self.remote_oid("main"), self.config["base"])


if __name__ == "__main__":
    if not sys.flags.isolated or not os.getuid():
        sys.exit("Use isolated Python as an unprivileged user")
    os.umask(0o077)
    suite = unittest.TestSuite(Publication(k) for k in sorted(vars(Publication)) if k.startswith("test_publish"))
    sys.exit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
