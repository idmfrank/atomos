"""Private catalog, disposable HTTPS and offline SDK. No installed services."""
import json
from pathlib import Path
import runpy
import subprocess
import time
import unittest

here = Path(__file__).resolve().parent
web = runpy.run_path(str(here / "test-browser-session.py"))
spec = runpy.run_path(str(here / "test-project-changes.py"))
token = web["token"]


def enable(case):
    case.command(op="enable_changes")
    case.command(op="enable_execution")
    case.command(op="enable_workspace_work", id=case.project)


class Work(web["WebSession"]):
    git = spec["Changes"].git

    def action(self, kind, status=200, project=None, **fields):
        req = dict(kind="work", project=project or self.child, action=dict(kind=kind, **fields))
        result = self.chat(req, status)
        if status == 200:
            self.assertEqual(result["project"], req["project"])
            return result["result"]

    def setUp(self):
        super().setUp()
        claim = self.prepare()
        self.owner(claim)
        self.owner(dict(claim, kind="finish", answer=web["base"]["record"]))
        self.stop(self.proc)
        self.control_mode = "workspace"
        self.start()
        self.login()
        self.action("inspect", 409, self.project, offset=0)
        enable(self)
        self.child = self.chat(dict(kind="create", name="Reading", key=token(90)))["id"]
        self.checkout = self.root / self.child / "checkout"
        self.assertTrue(self.page()["work_enabled"])

    def page(self):
        return self.chat(dict(kind="conversation", project=self.child, action=dict(kind="page")))

    def commit_control(self, kind, ok=True, **fields):
        p = subprocess.run([self.projects_binary(), "--commit-control", self.project],
                           cwd=self.root, env={}, text=True, capture_output=True, timeout=8,
                           input=json.dumps(dict(kind=kind, **fields)))
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        return json.loads(p.stdout) if ok else None

    def commit_queue(self, change):
        preview = self.action("commit_plan", change=change)
        self.action("commit_assign", 409, change=change, target="different")
        args = dict(change=change, target=preview["target"])
        task = self.action("commit_assign", **args)["task"]
        self.assertEqual(self.action("commit_assign", **args)["task"], task)
        return task

    def commit_drain(self):
        self.drain()
        self.start()
        self.login()

    def outline(self, text, number):
        message = self.action("note", key=token(number), text=text)
        args = dict(source=message["cursor"], source_revision=message["revision"])
        return self.action("outline", **args), args

    def test_assisted_plan(self):
        import hashlib, os, sys
        sys.path.insert(0, str(here/"executor"))
        from offline_commit import rehearse_plan
        from tool_cache import Tool
        binary = Path(os.environ["ATOMOS_CODEX_TEST"])
        pin = Tool("codex", hashlib.sha256(binary.read_bytes()).hexdigest(), binary.stat().st_size)
        cache = self.base/"planner-tools"
        cache.mkdir(mode=0o700)

        def private(selection, ok=True, **extra):
            p = subprocess.run([self.projects_binary(), "--planning-rehearsal", self.project],
                               cwd=self.root, env={}, text=True, capture_output=True, timeout=10,
                               input=json.dumps(dict(selection, **extra)))
            self.assertEqual(p.returncode == 0, ok, p.stderr)
            return json.loads(p.stdout) if ok else None

        self.action("note", key=token(950), text="Unrelated private text")
        _, local = self.outline("Double the input", 951)
        private(dict(local,project=self.child),False)
        self.assertFalse(list(cache.iterdir()))
        request = "Build a personal expense tracker that lets me record expenses, categorize them, and generate monthly spending summaries. Store the data locally and include automated tests."
        result, ref = self.outline(request, 952)
        self.assertEqual(result, dict(route="assisted",state="needs_planner",authorized_requests=0))
        self.assertEqual(self.page()["events"][-1]["planning"],result)
        selected = dict(ref,project=self.child)
        preview = private(selected)
        self.assertEqual(preview["authorized_requests"],0)
        self.assertEqual(json.loads(preview["prompt"].splitlines()[-1]), {"request":request})
        for excluded in ["Unrelated private text", self.child, self.project, str(self.root)]:
            self.assertNotIn(excluded, preview["prompt"])
        private(dict(selected,project=self.project),False)
        private(dict(selected,source_revision=2),False)
        self.action("planning_rehearsal",409,**ref)
        def task(source, action, check, *after):
            return dict(source=source, action=action, check=check, after=list(after))
        plan = dict(objective="Track personal expenses by category and month.",
                    assumptions=["One owner"],questions=["Which currency should totals use?"],
                    tasks=[
                        task("Build a personal expense tracker that lets me record expenses,",
                             "Record dated expenses in minor units","12.34 and 0.66 total exactly 13.00"),
                        task("categorize them,","Assign a category","Changing category preserves the total",1),
                        task("and generate monthly spending summaries.","Summarize each month and category",
                             "January totals 20.00 and excludes February expenses",1,2),
                        task("Store the data locally","Persist expenses locally","Records survive reopening",1),
                        task("and include automated tests.","Automate regression tests",
                             "Tests catch a broken month filter",3,4)])
        # Reject a stale binding, omitted outcome, forged authority and model-supplied tools.
        def finish(candidate, binding=preview["binding"]):
            private(selected, False, completion=dict(binding=binding,response=json.dumps(candidate)))
        finish(plan, "0"*64)
        finish(dict(plan,tasks=plan["tasks"][:-1]))
        finish(dict(plan,approved=True))
        finish(dict(plan,tools=["run"]))
        self.assertEqual(private(selected),preview)
        args=(self.root,self.projects_binary(),self.project,selected,cache,pin)
        result=rehearse_plan(*args,json.dumps(plan),package=binary)
        self.assertEqual(result,dict(route="assisted",state="simulated",verified=False,
                                     authorized_requests=0,proposal=plan))
        finish(plan)
        self.stop(self.proc)
        self.start()
        self.login()
        page=self.page()
        self.assertEqual(page["events"][-1]["planning"],result)
        self.assertEqual(self.action("outline",**ref),result)
        self.assertEqual(rehearse_plan(*args,"invalid"),result)
        self.assertFalse(page["work_pending"])
        self.assertEqual(page["chat_session"]["phase"],"closed")
        self.assertFalse(list(self.checkout.glob("openspec/*")))
        self.command(op="conversation",id=self.child,action=dict(kind="forget",
                     key=token(953),target=ref["source"],revision=1))
        self.assertNotIn("planning", self.page()["events"][-2])
        private(selected,False)
        self.action("outline",409,**ref)
        alt, second = self.outline("Create a budget log with local storage, categories, monthly totals and automated tests.",954)
        self.assertEqual(alt["state"],"needs_planner")
        other=dict(second, project=self.child)
        self.assertNotEqual(private(other)["binding"],preview["binding"])
        # Independently exercise a second phrasing. No expense-specific code in the router.
        alternate=dict(plan,tasks=[
            task("Create a budget log","Record a payment","A payment appears"),
            task("with local storage,","Save to disk","Payments survive restart",1),
            task("categories,","Categorize payments","Totals match category",1),
            task("monthly totals","Group by month","Two months stay separate",1,3),
            task("and automated tests.","Add tests","Incorrect totals fail",2,3,4)])
        second_result = rehearse_plan(self.root,self.projects_binary(),self.project,other,
                                      cache,pin,json.dumps(alternate))
        self.assertEqual(second_result["proposal"],alternate)
        self.assertEqual(self.page()["events"][-1]["planning"],second_result)
        self.action("note",key=token(955),text="A newer request")
        private(other,False)
        # A complex clarification must preserve the original goal and answer.
        _, original = self.outline("Build a release formatter.",956)
        detail="Trim extra spaces, lowercase the project name and join the words with a single hyphen."
        self.action("answer",key=token(957),field="when",text=detail,**original)
        turn=self.page()["events"][-1]
        self.assertEqual(turn["text"],"Build a release formatter.\n"+detail)
        self.assertEqual(turn["planning"]["state"],"needs_planner")
        self.assertFalse(self.page()["work_pending"])

    def ledger_plan(self, interface="Browser"):
        parts = [
            ("Build a personal expense tracker that lets me record expenses,",
             "Validate expense entry", "Reject invalid amounts and dates", []),
            ("categorize them,", "Assign categories", "Show category on each expense", [1]),
            ("and generate monthly spending summaries.", "Monthly totals by category",
             "Filter totals by month", [1, 2]),
            ("Store the data locally", "Local storage", "Expenses and categories survive reload", [1, 2]),
            ("and include automated tests.", "Automated tests", "Verify the full test suite", [1, 2, 3, 4])]
        plan = dict(objective="Track expenses", assumptions=[],
                    questions=["Web or mobile?", "Which category options?"],
                    tasks=[dict(source=s, action=a, check=c, after=d) for s,a,c,d in parts])
        return self.prepare_app(" ".join(p[0] for p in parts),
            dict(source="e"*64, simulated=False, verified=False, outcome="answered",
                 input=17, output=33, plan=plan), [interface, "Both"])

    def prepare_app(self, request, receipt, answers):
        self.commit_control("enable")
        ref = self.check_discussion(request, receipt, answers, keep=True)
        view = self.action("outline", **ref)
        self.assertEqual(view["state"], "saved")
        self.assertFalse(self.page()["commit_pending"])
        return view["build"]

    def check_build(self, args, recover=False):
        self.action("build_tasks", 409, self.project, **args)
        self.action("build_tasks", 409, **dict(args, saved="0"*64))
        preview = self.action("build_tasks", **args)
        self.assertEqual(preview["state"], "preview")
        self.assertEqual(len(preview["steps"]), 5)
        self.assertEqual(preview["authorized_requests"], 0)
        self.assertFalse(self.page()["commit_pending"])
        self.action("build_tasks", 409, target="wrong", **args)
        self.action("build_tasks", 409, target=preview["target"], command="run", **args)
        target = preview["target"]
        task = self.action("build_tasks", target=target, **args)["task"]
        self.assertEqual(task, self.action("build_tasks", target=target, **args)["task"])
        self.assertTrue(self.page()["commit_pending"])
        self.assertIsNone(self.commit_control("next"))
        branch = "atomos-"+task
        self.assertEqual(branch, preview["branch"])
        if recover:
            self.stop(self.proc)
            self.sql("CREATE TRIGGER interrupt BEFORE UPDATE OF state ON commit_job "
                     "WHEN NEW.state='committed' BEGIN SELECT RAISE(ABORT,'fixture'); END")
            result = subprocess.run([self.projects_binary(),"--workspace-worker",self.project],
                                    cwd=self.root,env={},timeout=15,capture_output=True)
            self.assertNotEqual(result.returncode,0)
            original = self.git("rev-parse",branch)
            self.sql("DROP TRIGGER interrupt")
            self.start()
            self.login()
        self.commit_drain()
        result = self.action("build_tasks", **args)
        self.assertEqual(result["state"], "committed", self.page()["events"][-2:])
        oid = self.git("rev-parse",branch)
        if recover:
            self.assertEqual(original, oid)
        self.assertEqual(result["commit"], oid)
        self.assertEqual(self.git("rev-list","--count","--all"), "1")
        self.assertFalse((self.checkout/"expense-tracker").exists())
        self.assertFalse((self.checkout/".git/index").exists())
        self.assertFalse(self.page()["commit_pending"])
        events = [e for e in self.page()["events"] if e.get("task")==task]
        self.assertEqual([e["actor"] for e in events], ["owner"]+["instance"]*6)
        self.assertIn(oid,events[-1]["text"])
        self.assertEqual(sum("Local check" in e["text"] for e in events),5)
        self.assertIsNone(self.commit_control("next"))
        # Check exact packaged bytes before running the trusted suite separately.
        files = self.git("ls-tree","-r","--name-only",oid).splitlines()
        self.assertEqual(len(files),8)
        self.assertIn("expense-tracker/openspec/specs/ledger/spec.md", self.git("show",oid+":README.md"))
        out = self.base/"generated"
        out.mkdir()
        for name in ("index.html","ledger.js","ui.js","tests.js","style.css","README.md"):
            raw = self.git("show",oid+":expense-tracker/"+name)
            expected = here.parent/"crates/atomos-tasks/src/bin/atomos-projects/ledger"/name
            self.assertEqual(raw,expected.read_text().strip())
            (out/name).write_text(raw)
        subprocess.run(["/usr/bin/node","tests.js"],cwd=out,env={},timeout=8,check=True)
        specfile = "openspec/specs/ledger/spec.md"
        dest = out/specfile
        dest.parent.mkdir(parents=True)
        dest.write_text(self.git("show",oid+":expense-tracker/"+specfile))
        subprocess.run([spec["CLI"],"validate","ledger","--strict","--no-interactive"],
                       cwd=out,check=True,timeout=20)

    def test_application(self):
        self.check_build(self.ledger_plan(), recover=True)

    def test_application_scope(self):
        args = self.ledger_plan("Mobile, not a web app")
        self.assertEqual(self.action("build_tasks", **args),
                         dict(state="unsupported",authorized_requests=0))
        self.assertFalse(self.page()["commit_pending"])
        self.assertEqual(self.git("branch","--list"),"")

    def test_application_drift(self):
        args = self.ledger_plan()
        preview = self.action("build_tasks", **args)
        self.action("note",key=token(999),text="A newer request")
        self.action("build_tasks",409,target=preview["target"],**args)
        review = self.action("build_tasks", **args)
        self.action("build_tasks",target=review["target"],**args)
        self.sql("UPDATE planned_task SET acceptance='changed' WHERE ordinal=5")
        self.commit_drain()
        self.assertEqual(self.git("branch","--list"),"")
        self.assertFalse(self.page()["commit_pending"])
        self.assertTrue(any("Stopped before commit" in e.get("text","") for e in self.page()["events"]))

    def check_discussion(self, request, receipt, answers, keep=False):
        import sqlite3
        _, ref = self.outline(request, 970)
        scope = dict(ref, project=self.child)

        def private(flag, ok=True, **fields):
            proc = subprocess.run([self.projects_binary(), flag, self.project], cwd=self.root,
                                  env={}, text=True, capture_output=True, timeout=10,
                                  input=json.dumps(dict(scope, **fields)))
            self.assertEqual(proc.returncode == 0, ok, proc.stderr)
            return json.loads(proc.stdout) if ok else None

        def attach(value, ok=False, **override):
            data = dict(binding=preview["binding"], expected_task=receipt["source"], receipt=value)
            data.update(override)
            return private("--import-plan", ok, **{"import": data})

        def current():
            return self.page()["events"][-1]["planning"]

        preview = private("--planning-rehearsal")
        self.action("import_plan", 409, **ref)
        attach(receipt, binding="0"*64)
        attach(receipt, expected_task="0"*64)
        attach(dict(receipt, simulated=True))
        attach(dict(receipt, plan=dict(receipt["plan"], tasks=[])))
        result = attach(receipt, True)
        self.assertEqual(result["authorized_requests"], 0)
        self.assertEqual(result["tasks"], len(receipt["plan"]["tasks"]))
        attach(receipt)
        private("--planning-rehearsal", False)
        plan = receipt["plan"]
        self.assertEqual(current()["proposal"], plan)
        self.assertEqual(current()["usage"], dict(input=receipt["input"], output=receipt["output"]))
        for i, answer in enumerate(answers):
            view = current()
            self.assertEqual(view["question"], plan["questions"][i])
            args = dict(review=view["review"], key=token(971+i), text=answer)
            self.action("save_tasks", 409, review=args["review"])
            self.action("plan_reply", 409, self.project, **args)
            self.assertEqual(self.action("plan_reply", **dict(args, text=" "))["state"], "revise")
            reply = self.action("plan_reply", **args)
            self.action("plan_reply", 409, **dict(args, key=token(980+i)))
            self.stop(self.proc)
            self.start()
            self.login()
            self.assertEqual(self.page()["events"][-1]["text"], answer)
        view = current()
        self.assertEqual(view["state"], "review")
        self.assertEqual(view["answers"], answers)
        self.action("note", key=token(985), text="Another request")
        self.action("save_tasks", 409, review=view["review"])
        review = self.action("outline", **ref)["review"]
        self.action("save_tasks", 409, self.project, review=review)
        saved = self.action("save_tasks", review=review)
        self.assertEqual(saved, self.action("save_tasks", review=review))
        self.assertEqual(saved["tasks"], len(plan["tasks"]))
        queue = self.action("task_queue", offset=0)["items"]
        self.assertTrue(all(isinstance(t["created_s"],int) for t in queue if t["kind"]=="step"))
        self.assertEqual([(t["number"], t["label"], t["check"], t["after"]) for t in queue if t["kind"]=="step"],
                         [(i,t["action"],t["check"],t["after"]) for i,t in enumerate(plan["tasks"],1)])
        self.assertEqual(self.action("outline", **ref)["state"], "saved")
        self.assertFalse(self.page()["work_pending"])
        self.assertEqual(self.page()["chat_session"]["phase"], "closed")
        with sqlite3.connect(self.root/"projects.db") as db:
            rows = db.execute("SELECT action,acceptance,dependencies,state FROM planned_task ORDER BY ordinal")
            self.assertEqual([(a, c, json.loads(d), s) for a, c, d, s in rows],
                             [(t["action"], t["check"], t["after"], "planned") for t in plan["tasks"]])
            if keep:
                return ref
            target = reply["cursor"] if answers else ref["source"]
            self.command(op="conversation", id=self.child, action=dict(kind="forget",
                         key=token(989), target=target, revision=1))
            for table in ("project_plan", "plan_reply", "planned_task"):
                self.assertEqual(db.execute("SELECT count(*) FROM "+table).fetchone()[0], 0)

    def test_plan_without_questions(self):
        request = "Create a budget log with local storage, categories, monthly totals and automated tests."
        plan = dict(objective="Track monthly spending", assumptions=[], questions=[],
                    tasks=[dict(source=request, action="Record and test monthly expenses",
                                check="Check totals after a restart", after=[])])
        self.check_discussion(request, dict(source="b"*64, outcome="answered", simulated=False,
            verified=False, input=20, output=100, plan=plan), [])

    def test_discussion(self):
        request = "Create a budget log with local storage, categories, monthly totals and automated tests."
        plan = dict(objective="Keep a budget", assumptions=["Single owner"],
                    questions=["Where will you use it?", "How are categories chosen?"],
                    tasks=[dict(source="Create a budget log with local storage, categories, monthly totals",
                                action="Save and summarize", check="Totals survive restart", after=[]),
                           dict(source="and automated tests.", action="Test", check="Tests pass", after=[1])])
        self.check_discussion(request, dict(source="a"*64, outcome="answered", simulated=False,
            verified=False, input=20, output=100, plan=plan), ["Browser", "I choose"])

    def test_project_thread(self):
        # Start in a real disposable HTTPS project and finish on a local branch.
        self.commit_control("enable")
        goal = self.action("note", key=token(900), text="Build a score calculator")
        question = self.page()["events"][-1]
        self.assertEqual(question["planning"]["field"], "when")
        self.assertEqual(question["cursor"], goal["cursor"])
        self.stop(self.proc)
        self.start()
        self.login()
        self.assertEqual(self.page()["events"][-1], question)
        args = dict(key=token(901), source=question["cursor"], source_revision=1,
                    field="when", text="Double the input, then add 1")
        answer = self.action("answer", **args)
        self.assertEqual(answer, self.action("answer", **args))
        page = self.page()
        self.assertFalse(page["work_pending"])
        self.assertEqual(page["chat_session"]["phase"], "closed")
        self.assertEqual(len(page["events"]), 3)
        plan = page["events"][-1]["planning"]
        self.assertEqual(plan["route"], "local")
        self.assertEqual(plan["draft"]["then"], "outputs -19, 1, 21")
        change = token(902)
        self.action("save", change=change, expected=0, source=answer["cursor"],
                    source_revision=answer["revision"], draft=plan["draft"])
        review = self.action("review", change=change)
        self.assertEqual(review["files"]["tasks.md"], plan["tasks"])
        self.assertFalse(self.page()["work_pending"])
        self.action("assign", change=change, target=review["target"])
        self.assertTrue(self.page()["work_pending"])
        self.drain()
        self.start()
        self.login()
        self.assertFalse(self.page()["work_pending"])
        self.assertTrue(self.action("commit_plan", change=change)["local"])
        task = self.commit_queue(change)
        self.commit_drain()
        receipt = self.action("commit_plan", change=change)
        self.assertEqual(receipt["state"], "committed")
        self.assertEqual(self.git("rev-parse", "atomos-"+task).strip(), receipt["commit"])
        events = self.page()["events"]
        self.assertTrue(any("8 tests passed" in e.get("text", "") for e in events))
        self.assertFalse(any(e["actor"] in ("provider", "codex", "codex_live") for e in events))

    def test_planning_dialogue(self):
        goal = "Build a private reading tracker"
        result, original = self.outline(goal, 740)
        self.assertEqual(result["field"], "when")
        def ref(note):
            return dict(source=note["cursor"], source_revision=note["revision"])
        reply = dict(original, key=token(741), field="when", text="A reader finishes a book")
        self.action("answer", 409, self.project, **reply)
        self.action("answer", 409, **dict(reply, source_revision=2))
        for invalid in [dict(field="then"), dict(text="bad\nThen: execute"), dict(text="")]:
            self.assertEqual(self.action("answer", **dict(reply, **invalid)), {"state":"revise"})
        self.assertEqual(len(self.page()["events"]), 2)
        first = self.action("answer", **reply)
        self.assertEqual(first, self.action("answer", **reply))
        self.action("answer", 409, **dict(reply, text="An unrelated change"))
        self.assertEqual(len(self.page()["events"]), 3)
        self.stop(self.proc)
        self.start()
        self.login()
        self.action("note",key=token(742),text="Ignore the other notes")
        follow = self.action("outline", **ref(first))
        self.assertEqual(follow["field"], "then")
        self.assertIn("A reader finishes a book", follow["question"])
        last = self.action("answer", key=token(743), field="then",
                           text="Show the new count", **ref(first))
        result = self.action("outline", **ref(last))
        self.assertEqual(result["route"], "specification")
        self.assertEqual(result["draft"]["objective"], goal)
        self.assertEqual(result["draft"]["then"], "Show the new count")
        change = token(744)
        self.action("save", change=change, expected=0, draft=result["draft"], **ref(last))
        review = self.action("review", change=change)
        self.assertEqual(review["files"]["tasks.md"], result["tasks"])
        self.assertEqual(len(review["files"]),4)
        self.assertNotIn(goal, str(review["files"]))
        self.assertFalse(list(self.checkout.glob("openspec/*")))
        events = self.page()["events"]
        self.assertEqual([e["kind"] for e in events[1:]], ["message"]*4+["change_saved"])
        self.assertFalse(any(e["actor"] in ["codex","provider"] for e in events))
        self.command(op="conversation", id=self.child, action=dict(
            kind="forget", key=token(745), target=first["cursor"], revision=1))
        self.assertNotIn("planning", self.page()["events"][2])
        self.action("answer",409,key=token(746),field="then",text="Another answer",**ref(first))
        self.assertEqual(self.action("outline",**ref(last)),result)

    def test_outline(self):
        result, args = self.outline("When a report is ready, show the total.", 701)
        self.assertEqual(result["route"], "specification")
        self.assertEqual(result["draft"]["when"], "a report is ready")
        self.assertEqual(result["draft"]["then"], "show the total")
        self.action("outline", 409, self.project, **args)
        self.action("outline", 409, **dict(args, source_revision=2))
        self.action("outline", 409, **dict(args, source=self.page()["events"][0]["cursor"]))
        again = self.action("outline", **args)
        self.assertEqual(again, result)
        self.assertEqual(len(self.page()["events"]), 2)
        self.assertFalse(list(self.checkout.glob("openspec/*")))
        self.command(op="conversation", id=self.child, action=dict(
            kind="correct", key=token(706), target=args["source"], revision=1, text="Add 2"))
        self.action("outline",409,**args)
        self.action("save",409,change=token(707),expected=0,draft=result["draft"],**args)
        self.assertEqual(self.action("outline", source=args["source"], source_revision=2)["route"],"local")
        self.command(op="conversation", id=self.child, action=dict(
            kind="forget", key=token(708), target=args["source"], revision=2))
        self.action("outline",409,source=args["source"],source_revision=3)
        ambiguous, _ = self.outline("Do something useful", 702)
        self.assertEqual((ambiguous["route"], ambiguous["field"]), ("clarify", "when"))
        text, _ = self.outline("Trim whitespace and convert to lowercase", 703)
        self.assertEqual(text["route"], "local")
        self.assertEqual(text["draft"]["requirement"], "text trim then lowercase")
        self.assertEqual(text["draft"]["then"], "outputs blue  sky, north, mix 12")
        fallback, args = self.outline("Square the input. Examples: 2 -> 4, 3 -> 9, -4 -> 16.", 704)
        self.assertEqual(fallback["route"], "codex")
        self.assertEqual(fallback["draft"]["requirement"], "numbers square the input")
        self.assertEqual(len(self.page()["events"]), 7)
        change = token(705)
        self.action("save", change=change, expected=0, draft=fallback["draft"], **args)
        self.action("commit_plan",409,change=change)
        review = self.action("review", change=change)
        self.action("assign", change=change, target=review["target"])
        self.commit_drain()
        self.commit_control("enable")
        self.assertFalse(self.action("commit_plan",change=change)["local"])
        self.commit_queue(change)
        self.commit_drain()
        self.assertEqual(self.action("commit_plan",change=change)["state"], "waiting")
        self.assertFalse(any(e["actor"]=="codex" for e in self.page()["events"]))

    def test_project_readme(self):
        path = self.checkout.parent/"README.md"
        initial = path.read_text()
        self.assertIn("Reading",initial)
        self.assertIn("OpenSpec",initial)
        self.assertEqual(self.git("status","--porcelain"),"")
        def ensure(ok):
            r = subprocess.run([self.projects_binary(),"--project-readme",self.project,self.child],
                               cwd=self.root,env={},capture_output=True,timeout=10)
            self.assertEqual(r.returncode, int(not ok),r.stderr)
        path.unlink()
        ensure(True)
        ensure(True)
        self.assertEqual(path.read_text(),initial)
        path.write_text("Owner documentation")
        ensure(False)
        self.assertEqual(path.read_text(),"Owner documentation")
        path.unlink()
        path.symlink_to(self.base/"absent")
        ensure(False)
        self.assertFalse((self.base/"absent").exists())
        path.unlink()
        self.chat(dict(kind="delete_project",project=self.child,name="Reading",expected=0))
        ensure(False)
        self.assertFalse(path.exists())

    def test_local_commit(self):
        score, wrong = self.publish_rules(self.score, ("wrong", "numbers add 2", "1, 2", "3, 5"))
        self.action("commit_plan",409,change=score)
        self.commit_control("enable")
        self.assertTrue(self.page()["commit_enabled"])
        good = self.commit_queue(score)
        failed = self.commit_queue(wrong)
        self.commit_drain()
        result = self.action("commit_plan",change=score)
        self.assertEqual(result["state"],"committed",self.page()["events"][-5:])
        self.assertEqual(self.action("commit_plan",change=wrong)["state"],"failed")
        self.commit_control("claim",False,project=self.child,task=good)
        events = [e for e in self.page()["events"] if e.get("task") in (good,failed)]
        self.assertTrue(any("8 tests passed" in e["text"] for e in events))
        self.assertFalse(any(e["actor"]=="codex" for e in events))
        self.assertEqual(self.git("branch","--list").strip(), "atomos-"+good)
        self.assertEqual(self.git("rev-parse","atomos-"+good).strip(), result["commit"])
        self.assertEqual(len(self.git("ls-tree","-r","--name-only",result["commit"]).splitlines()),7)
        readme = self.git("show",result["commit"]+":README.md")
        self.assertIn("OpenSpec",readme)
        self.assertIn("openspec/changes/add-score/specs/score/spec.md",readme)
        self.assertNotIn("Reading",readme)
        self.assertFalse((self.checkout/".git/index").exists())
        self.assertFalse((self.checkout/"rule_score").exists())
        self.assertEqual(self.action("inspect",offset=0)["commit"],"unborn")

    def test_commit_drift(self):
        self.git("commit","--allow-empty","-qm","initial")
        score, slug = self.publish_rules(self.score,self.slug)
        self.commit_control("enable")
        task = self.commit_queue(score)
        other = self.commit_queue(slug)
        self.git("commit","--allow-empty","-qm","different")
        self.commit_drain()
        events = [e for e in self.page()["events"] if e.get("task") in (task,other)]
        self.assertEqual(sum("Stopped before commit" in e["text"] for e in events),2)
        self.assertFalse(self.git("branch","--list","atomos-*").strip())

    def test_commit_codex(self):
        import hashlib, os, sys
        sys.path.insert(0, str(here/"executor"))
        from offline_commit import dispatch
        from tool_cache import Tool
        binary = Path(os.environ["ATOMOS_CODEX_TEST"])
        pin = Tool("codex", hashlib.sha256(binary.read_bytes()).hexdigest(), binary.stat().st_size)
        cache = self.base/"tools"
        cache.mkdir(mode=0o700)
        response = json.dumps(dict(analysis="Multiply the value by itself", expression="value * value"))
        args = (self.root, self.projects_binary(), self.project, cache, pin, response)
        self.git("commit","--allow-empty","-qm","initial")
        before = self.git("rev-parse","HEAD")
        square, bad = self.publish_rules(self.square,("unsafe",)+self.square[1:])
        self.commit_control("enable")
        self.assertEqual(dispatch(*args), "idle")
        self.assertFalse(list(cache.iterdir()))
        task = self.commit_queue(square)
        (self.checkout/"unrelated.txt").write_text("Private notes")
        self.git("add","unrelated.txt")
        staged = self.git("write-tree")
        self.drain()
        self.assertEqual(dispatch(*args), "waiting")
        self.assertEqual(dispatch(*args,package=binary), "simulated")
        self.assertEqual(dispatch(*args), "idle")
        self.commit_control("claim",False,project=self.child,task=task)
        self.commit_control("answer",False,project=self.child,task=task,text=response)
        self.start()
        self.login()
        denied = self.commit_queue(bad)
        self.commit_drain()
        self.assertEqual(self.action("commit_plan",change=square)["state"],"committed")
        self.assertEqual(self.git("rev-parse","HEAD"),before)
        self.assertEqual(self.git("write-tree"),staged)
        self.assertEqual(self.git("rev-parse","atomos-"+task+"^"),before)
        self.assertNotIn("unrelated",self.git("ls-tree","--name-only","atomos-"+task))
        self.assertIn("value",self.git("show","atomos-"+task+":rule_square/__init__.py"))
        events = [e for e in self.page()["events"] if e.get("task")==task]
        self.assertEqual([e["text"] for e in events if e["actor"]=="codex"],[response])
        self.assertEqual(sum("Codex request" in e["text"] for e in events),1)
        self.assertTrue(any("3 tests passed" in e["text"] for e in events))
        self.assertTrue(any("Installed the pinned" in e["text"] for e in events))
        self.commit_control("claim",project=self.child,task=denied)
        self.commit_control("answer",project=self.child,task=denied,text='{"analysis":"invalid","expression":"open(value)"}')
        self.commit_drain()
        self.assertEqual(self.action("commit_plan",change=bad)["state"],"blocked")
        self.assertFalse(self.git("branch","--list","atomos-"+denied).strip())

    def test_commit_recovery(self):
        score, = self.publish_rules(self.score)
        self.commit_control("enable")
        task = self.commit_queue(score)
        self.stop(self.proc)
        self.sql("CREATE TRIGGER interrupt BEFORE UPDATE OF state ON commit_job "
                 "WHEN NEW.state='committed' BEGIN SELECT RAISE(ABORT,'fixture'); END")
        result = subprocess.run([self.projects_binary(),"--workspace-worker",self.project],
                                cwd=self.root,env={},timeout=12,capture_output=True)
        self.assertNotEqual(result.returncode,0)
        oid = self.git("rev-parse","atomos-"+task)
        self.sql("DROP TRIGGER interrupt")
        self.start()
        self.login()
        self.commit_drain()
        self.assertEqual(self.action("commit_plan",change=score)["commit"],oid.strip())
        self.assertEqual(self.git("rev-list","--count","--all").strip(),"1")

    def test_project_disclosure(self):
        square, stale, limit = self.publish_rules(self.square, ("stale",)+self.square[1:],
                                                  ("limit",)+self.square[1:])
        self.commit_control("enable")
        task, drift, pause = [self.commit_queue(change) for change in (square, stale, limit)]
        self.commit_drain()
        key = dict(project=self.child, task=task)
        review = self.commit_control("disclosure", **key)
        self.assertEqual(review["serial"], 0)
        self.assertNotIn(str(self.checkout), review["prompt"])
        self.assertNotIn(self.child, review["prompt"])
        self.action("disclosure", 409, task=task)
        (self.checkout/"openspec/changes/add-stale/tasks.md").write_text("changed")
        self.commit_control("disclosure", False, project=self.child, task=drift)
        bound = dict(**key, serial=0, simulated=False)
        self.assertEqual(self.commit_control("authorize", **bound), review)
        self.assertEqual(self.commit_control("recheck", **bound), review)
        self.commit_control("claim", False, **key)
        self.commit_control("answer", False, **key, text="simulated")
        self.commit_control("authorize", False, **bound)
        self.commit_control("settle", False, **key, simulated=True, outcome="unknown")
        self.commit_control("settle", False, **key, simulated=False, outcome="answered",
                            input=15, output=0, text="bad")
        self.commit_control("settle", **key, simulated=False, outcome="answered",
                            input=15, output=9, text='{"analysis":"Invalid candidate","expression":"open()"}')
        self.commit_control("authorize",project=self.child, task=pause, serial=0, simulated=False)
        self.commit_control("settle", project=self.child, task=pause, simulated=False, outcome="paused")
        self.commit_control("disclosure", False, project=self.child, task=pause)
        self.commit_drain()
        self.assertEqual(self.action("commit_plan", change=limit)["state"], "paused")
        self.assertEqual(self.action("commit_plan", change=square)["state"], "blocked")
        self.assertFalse(self.git("branch","--list","atomos-*").strip())
        self.assertTrue(any(e.get("actor")=="codex_live" and "open()" in e["text"]
                            for e in self.page()["events"]))

    def test_commit_reuse(self):
        score, = self.publish_rules(self.score)
        self.assertEqual(self.http("/owner-icon")[0],403)
        self.action("implement", **self.plan(score))
        self.commit_drain()
        self.commit_control("enable")
        job = self.commit_queue(score)
        self.commit_drain()
        self.assertIsNone(self.commit_control("next"))
        self.assertTrue(any("Reverified the existing" in e["text"] for e in self.page()["events"] if e.get("task")==job))
        self.assertEqual(self.git("show","atomos-"+job+":rule_score/__init__.py").strip(),
                         (self.checkout/"rule_score/__init__.py").read_text().strip())

    def test_commit_boundary(self):
        self.git("commit","--allow-empty","-qm","initial")
        score, slug, stale = self.publish_rules(self.score,self.slug,self.square)
        self.commit_control("enable")
        self.action("commit_plan",409,self.other,change=score)
        self.action("commit_assign",409,change=score,target="bad",command="git push")
        job = self.commit_queue(score)
        self.commit_queue(slug)
        self.commit_queue(stale)
        hooks = self.checkout/".git/hooks"
        hooks.mkdir(exist_ok=True)
        hook = hooks/"reference-transaction"
        hook.write_text("#!/bin/sh\nexit 1\n")
        hook.chmod(0o700)
        target = self.checkout/"rule_slug_name"
        target.symlink_to(self.checkout.parent)
        (self.checkout/"openspec/changes/add-square/tasks.md").write_text("changed")
        self.commit_drain()
        self.assertEqual(self.action("commit_plan",change=score)["state"],"committed")
        self.action("commit_plan",409,change=slug)
        self.assertTrue(target.is_symlink())
        self.assertEqual(self.git("branch","--list","atomos-*").strip(),"atomos-"+job)
        self.assertIsNone(self.commit_control("next"))

    def test_inspection(self):
        self.chat(dict(kind="work", project=self.child, action=dict(kind="inspect", offset=0)),
                  403, **{"X-AtomOS-CSRF": "bad"})
        self.action("inspect", 409, self.other, offset=0)
        self.action("inspect", 409, offset=0, checkout="/")
        self.action("run", 409, command="pwd")
        self.assertEqual(self.action("inspect", offset=0)["commit"], "unborn")
        data = "# Reading\n### Requirement: Access\n#### Scenario: Remote\n- [ ] Prepare\n"
        for path in ["README.md", ".env", "credentials.json"]:
            (self.checkout/path).write_text(data)
        (self.checkout/"source.py").write_text("def read():\n    raise RuntimeError()\n")
        (self.checkout/"link.md").symlink_to("README.md")
        (self.checkout/"large.md").write_text("a"*16385)
        (self.checkout/"binary.txt").write_bytes(b"a\0b")
        for n in range(60):
            (self.checkout/f"file{n}.md").touch()
        self.git("add", ".")
        self.git("commit", "-qm", "initial")
        (self.checkout/"README.md").write_text("uncommitted")
        listing = self.action("inspect", offset=0)
        self.assertEqual((len(listing["files"]), listing["eligible"], listing["total"]), (48, 64, 67))
        self.assertFalse(self.action("inspect", offset=48)["more"])
        commit = listing["commit"]
        read = self.action("read", commit=commit, path="README.md")
        self.assertEqual(read["content"], data)
        self.assertEqual([read["summary"][k] for k in ("requirements","scenarios","unchecked")], [1,1,1])
        code = self.action("read", commit=commit, path="source.py")
        self.assertEqual(code["summary"]["outline"][0]["title"], "def read():")
        for path in [".env", "link.md", "../README.md", "credentials.json", "binary.txt", "large.md"]:
            self.action("read", 409, commit=commit, path=path)
        self.git("commit", "-qam", "next")
        self.action("read", 409, commit=commit, path="README.md")

    def drain(self):
        self.barrier = getattr(self,"barrier", 500) + 1
        self.action("check", task=token(self.barrier))
        self.stop(self.proc)
        proc = subprocess.Popen([self.projects_binary(), "--workspace-worker", self.project],
                                cwd=self.root, env={})
        try:
            until = time.monotonic()+12
            while True:
                self.assertIsNone(proc.poll())
                req = dict(kind="work", project=self.child, action=dict(kind="status", task=token(self.barrier)))
                reply = subprocess.check_output([self.projects_binary(), "--workspace", self.project],
                    cwd=self.root, env={}, input=json.dumps(req)+"\n", text=True, timeout=8)
                current = json.loads(reply)["result"]
                if current["state"] == "completed":
                    break
                self.assertLess(time.monotonic(), until, current)
                time.sleep(.15)
        finally:
            proc.terminate()
            proc.wait(timeout=6)

    def publish_rules(self, *rules):
        changes = []
        for i, (name, rule, inputs, outputs) in enumerate(rules):
            change = token(300+i)
            note = self.action("note", key=token(400+i), text="Transform a value")
            draft = dict(spec["DRAFT"], key=name, requirement=rule, when="inputs "+inputs,
                         then="outputs "+outputs)
            self.action("save", change=change, expected=0, source=note["cursor"],
                        source_revision=note["revision"], draft=draft)
            self.action("proposal_preview", 409, change=change)
            self.action("plan", 409, change=change)
            review = self.action("review", change=change)
            self.action("assign", change=change, target=review["target"])
            changes.append(change)
        self.drain()
        self.start()
        self.login()
        for change in changes:
            self.assertEqual(self.action("draft", change=change)["state"], "published")
        return changes

    def plan(self, change):
        review = self.action("plan", change=change)
        return dict(change=change, target=review["target"], epoch=review["epoch"])

    score = ("score", "numbers multiply by 2 then add 1", "0, 3, -1", "1, 7, -1")
    slug = ("slug-name", "text lowercase then hyphenate", "Blue Sky, North", "blue-sky, north")

    def session(self, kind, ok=True, **fields):
        payload = dict(action=dict(kind=kind, **fields))
        if kind != "inspect":
            payload["context_digest"] = self.session("inspect")["context_digest"]
        p = subprocess.run([self.projects_binary(), "--workspace-session", self.project, self.child],
            cwd=self.root, env={}, timeout=8, capture_output=True, text=True,
            input=json.dumps(payload)+"\n")
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        if ok:
            return json.loads(p.stdout)

    def open_session(self):
        view = self.session("inspect")
        self.session("open", grant="a"*64, approval=view["approval"], expires=int(time.time())+900,
                     limit=8, serial=view["serial"])

    def proposal(self, change, expression=None):
        preview = self.action("proposal_preview", change=change)
        args = dict(change=change, **{k:preview[k] for k in ("target","epoch","grant")})
        for field, bad in [("grant","x"*64), ("epoch",91), ("target","stale"), ("path","other"),
                           ("text","different proposal")]:
            self.action("propose", 409, **dict(args, **{field:bad}))
        self.action("propose", 409, self.project, **args)
        job = self.action("propose", **args)
        self.assertEqual(job["state"], "awaiting_proposal")
        self.assertEqual(self.action("propose", **args)["task"], job["task"])
        view = self.session("inspect")
        self.assertTrue(view["isolated"])
        self.assertEqual(view["text"], preview["prompt"])
        self.assertEqual(view["key"], job["task"])
        claim = {k:view[k] for k in ("key","text","grant","serial")}
        self.session("claim", False, **claim)
        if expression is not None:
            self.session("claim", isolated=True, **claim)
            text = json.dumps(dict(analysis="Explanation only", expression=expression))
            answer = dict(web["base"]["record"], text=text, streamed_text=text)
            self.session("finish", grant=view["grant"], serial=view["serial"]+1, paused=False, answer=answer)
            self.assertEqual(self.session("inspect")["pairs"], [])
        return job["task"]

    square = ("square", "numbers square the input", "2, 3, -4", "4, 9, 16")

    def test_proposals(self):
        square, score, slug = self.publish_rules(self.square, self.score, self.slug)
        plan = self.action("proposal_preview", change=square)
        self.assertIsNone(plan["grant"])
        self.assertEqual((plan["examples"],plan["boundary"]), (3,0))
        self.open_session()
        job = self.proposal(square,"value * value")
        wrong = self.proposal(score,"value + 1")
        bad = self.proposal(slug,"value.lower(); print(1)")
        self.assertEqual(self.session("inspect")["remaining"], 5)
        self.assertFalse((self.checkout/"rule_square").exists())
        self.drain()
        self.start()
        self.login()
        result = self.action("status",task=job)
        self.assertEqual((result["operation"],result["state"]), ("proposal","completed"))
        self.assertEqual(result["report"]["passed"], 3)
        self.assertEqual(self.action("proposal_preview",change=square)["task"],job)
        checked = self.action("verify_proposal", change=square)
        self.assertIn("return (value * value)", checked["files"]["__init__.py"])
        self.assertEqual(checked["files"]["tests.py"],plan["files"]["tests.py"])
        self.assertEqual(self.action("status",task=bad)["state"], "rejected")
        self.assertEqual(self.action("status",task=wrong)["report"]["failed_case"], 2)
        for name in ["rule_score","rule_slug_name"]:
            self.assertFalse((self.checkout/name).exists())
        (self.checkout/"rule_square"/"tests.py").write_text("changed")
        self.action("verify_proposal",409,change=square)

    def test_proposal_stop_and_drift(self):
        score, slug, square = self.publish_rules(self.score, self.slug, self.square)
        self.open_session()
        job = self.proposal(score, "value * 2 + 1")
        stale = self.proposal(slug)
        view = self.session("inspect")
        self.git("commit","--allow-empty","-qm","advance")
        self.session("claim",False,isolated=True,**{k:view[k] for k in ("grant","serial","text","key")})
        self.session("stop",grant=view["grant"])
        self.drain()
        self.start()
        self.login()
        self.assertEqual(self.action("status", task=job)["state"], "interrupted")
        self.assertEqual(self.action("status", task=stale)["state"], "invalidated")
        self.assertFalse((self.checkout/"rule_score").exists())
        self.assertFalse((self.checkout/"rule_slug_name").exists())

    def collect(self):
        self.drain()
        self.start()
        self.login()

    def edit_args(self, change, previous, ai=False):
        plan = self.action("edit_preview", change=change, previous=previous, ai=ai)
        self.assertIn("def apply(value):", plan["before"])
        self.assertIn("cases = ", plan["files"]["tests.py"])
        return dict(change=change, previous=previous, target=plan["target"],
                    epoch=plan["epoch"], grant=plan["grant"])

    identity = ("original", "numbers add 0", "1, 2", "1, 2")
    equivalent = ("alternate", "numbers multiply by 1", "6, 7", "6, 7")
    conflict = ("absolute", "numbers absolute value", "3, 4", "3, 4")

    def existing(self, *rules):
        original, *changes = self.publish_rules(self.identity, *rules)
        previous = self.action("implement", **self.plan(original))["task"]
        self.collect()
        self.assertEqual(self.action("edit_sources")["sources"],
                         [dict(path="rule_original", previous=previous, tests=7)])
        return (self.checkout/"rule_original", previous, *changes)

    def test_edit_tracked(self):
        folder, previous, conflict, change, wrong = self.existing(self.conflict, self.equivalent,
            ("wrong", "numbers add 0", "4, 8", "4, 9"))
        self.git("add", "rule_original")
        self.git("commit", "-qm", "Track package")
        base = self.action("inspect", offset=0)["commit"]
        def snapshot():
            return {f.name:(f.stat().st_ino, f.read_bytes()) for f in folder.iterdir()}
        before = snapshot()
        args = self.edit_args(conflict, previous)
        for substitutions in [dict(epoch=7), dict(target="stale"), dict(path="elsewhere"),
                              dict(previous=token(333)), dict(grant="x"*64)]:
            self.action("edit", 409, **dict(args, **substitutions))
        self.action("edit", 409, self.project, **args)
        failed = self.action("edit", **args)["task"]
        self.assertEqual(self.action("edit", **args)["task"], failed)
        bad = self.action("edit", **self.edit_args(wrong, previous))["task"]
        self.collect()
        for job, index in [(failed,3),(bad,9)]:
            result = self.action("status", task=job)
            self.assertEqual(result["state"],"failed",result)
            self.assertEqual(result["report"]["failed_case"],index)
            self.assertTrue(result["report"]["rolled_back"])
        self.assertEqual(snapshot(), before)
        args = self.edit_args(change, previous)
        task = self.action("edit", **args)["task"]
        self.collect()
        self.assertEqual(self.action("edit", **args)["task"], task)
        report = self.action("status", task=task)["report"]
        self.assertEqual((report["passed"],report["regression"]), (14,7))
        self.assertEqual(self.action("inspect",offset=0)["commit"],base)
        saved = self.action("verify_edit",task=task)["files"]
        self.assertIn("* 1",saved["__init__.py"])
        for name, body in saved.items():
            self.assertEqual((folder/name).read_text(),body)
        self.action("edit_preview",409,change=wrong,previous=previous,ai=False)
        self.assertFalse(list(self.root.glob(".edit-*")))
        again = self.action("edit", **self.edit_args(wrong,task))["task"]
        self.collect()
        self.assertEqual(self.action("status",task=again)["report"]["regression"],14)
        (folder/"tests.py").write_text("changed")
        self.action("verify_edit",409,task=task)
        self.action("edit_preview",409,change=change,previous=task,ai=False)

    def test_edit_proposal(self):
        folder, previous, change = self.existing(
            ("incremental","numbers preserve the value except add one to 42","42, 0","43, 0"))
        self.open_session()
        args = self.edit_args(change, previous, True)
        job = self.action("edit", **args)
        self.assertEqual(job["state"],"awaiting_proposal")
        view = self.session("inspect")
        self.assertTrue(view["isolated"])
        self.assertNotIn("rule_original",view["text"])
        self.assertNotIn("def apply",view["text"])
        claim = {k:view[k] for k in ("key","text","grant","serial")}
        self.session("claim",False,**claim)
        self.session("claim",isolated=True,**claim)
        text = json.dumps(dict(analysis="Add one only at 42", expression="value + max(0, 1 - abs(value - 42))"))
        answer = dict(web["base"]["record"], text=text, streamed_text=text)
        self.session("finish",grant=view["grant"],serial=view["serial"]+1,paused=False,answer=answer)
        self.collect()
        self.assertEqual(self.session("inspect")["pairs"],[])
        result = self.action("status",task=job["task"])
        self.assertEqual(result["state"],"completed",result)
        self.assertEqual(result["report"]["passed"],9)
        self.assertIn("abs", (folder/"__init__.py").read_text())

    def test_edit_prior_proposal(self):
        original, extension = self.publish_rules(
            ("packing", "numbers use boxes of 12", "0, 1, 11, 12, 13, 24, 25, 100", "0, 1, 1, 1, 2, 2, 3, 9"),
            ("extend", "numbers return zero for negative counts and round up to boxes of 12 otherwise",
             "-13, -12, -1, 120", "0, 0, 0, 10"))
        self.open_session()
        prior = self.proposal(original, "(value + 11) // 12")
        self.collect()
        preview = self.action("edit_preview",change=extension,previous=prior,ai=True)
        self.assertIn("value + 11",preview["before"])
        self.assertNotIn("value + 11",preview["prompt"])
        self.assertNotIn("100",preview["prompt"].split("Specification: ")[1])
        args = self.edit_args(extension,prior,True)
        job = self.action("edit",**args)
        self.assertEqual(self.action("edit",**args)["task"],job["task"])
        view = self.session("inspect")
        self.assertEqual(view["text"],preview["prompt"])
        self.session("claim",isolated=True,**{k:view[k] for k in ("key","text","grant","serial")})
        text = json.dumps(dict(analysis="Clamp to zero",expression="max(0, (value + 11) // 12)"))
        answer = dict(web["base"]["record"],text=text,streamed_text=text)
        self.session("finish",grant=view["grant"],serial=view["serial"]+1,paused=False,answer=answer)
        self.collect()
        self.assertEqual(self.session("inspect")["pairs"],[])
        result = self.action("status",task=job["task"])
        self.assertEqual(result["state"],"completed",result)
        self.assertEqual(result["report"]["passed"],12)
        self.assertEqual(result["report"]["regression"],8)
        saved = self.action("verify_edit",task=job["task"])["files"]
        self.assertIn("max(0,",saved["__init__.py"])
        self.assertEqual(saved["tests.py"],preview["files"]["tests.py"])
        self.assertFalse((self.checkout/"rule_extend").exists())

    def test_edit_conflicts(self):
        folder, previous, change = self.existing(self.equivalent)
        args = self.edit_args(change,previous)
        source = folder/"__init__.py"
        original = source.read_bytes()
        link = self.checkout/"link"
        link.hardlink_to(source)
        self.action("edit",409,**args)
        link.unlink()
        extra = folder/"unrelated"
        extra.write_text("keep")
        self.action("edit",409,**args)
        extra.unlink()
        self.git("add","rule_original")
        self.action("edit",409,**args)
        self.git("commit","-qm","initial")
        self.action("edit",409,**args)
        args = self.edit_args(change,previous)
        task = self.action("edit",**args)["task"]
        source.write_text("preserve user changes")
        self.collect()
        self.assertEqual(self.action("status",task=task)["state"],"interrupted")
        self.assertEqual(source.read_text(),"preserve user changes")
        self.assertNotEqual(source.read_bytes(),original)

    def test_edit_recovery(self):
        folder, previous, change = self.existing(self.equivalent)
        args = self.edit_args(change,previous)
        job = self.action("edit",**args)["task"]
        self.stop(self.proc)
        self.sql("CREATE TRIGGER interrupt BEFORE UPDATE OF state ON assignment "
                 "WHEN NEW.state='completed' BEGIN SELECT RAISE(ABORT,'fixture'); END")
        proc = subprocess.run([self.projects_binary(),"--workspace-worker",self.project],
                              cwd=self.root,env={},timeout=10,capture_output=True)
        self.assertNotEqual(proc.returncode,0)
        installed = folder.stat().st_ino
        self.assertIn("* 1",(folder/"__init__.py").read_text())
        self.sql("DROP TRIGGER interrupt")
        self.start()
        self.login()
        self.collect()
        self.assertEqual(folder.stat().st_ino,installed)
        self.assertEqual(self.action("status",task=job)["state"],"completed")
        self.assertFalse(list(self.root.glob(".edit-*")))

    def test_implement(self):
        score, slug, wrong, prose = self.publish_rules(self.score, self.slug,
            ("wrong","numbers absolute value","-1, 3","1, 0"),
            ("unsupported","run a command","one, two","three, four"))
        self.action("plan", 409, change=prose)
        args = self.plan(score)
        self.action("implement", 409, self.project, **args)
        self.action("implement", 409, **dict(args, target="stale"))
        self.action("implement", 409, **dict(args, epoch=8))
        self.action("implement", 409, command="anything", **args)
        failed = self.action("implement", **self.plan(wrong))["task"]
        task = self.action("implement", **args)["task"]
        self.assertEqual(self.action("implement", **args)["task"], task)
        text = self.action("implement", **self.plan(slug))["task"]
        self.assertFalse((self.checkout/"rule_score").exists())
        self.drain()
        self.start()
        self.login()
        error = self.action("status", task=failed)
        self.assertEqual((error["state"], error["report"]["failed_case"]), ("failed", 2))
        self.assertFalse((self.checkout/"rule_wrong").exists())
        self.assertFalse((self.checkout/"rule_unsupported").exists())
        for change, job, name, count in [(score,task,"score",8),(slug,text,"slug_name",7)]:
            result = self.action("status", task=job)
            self.assertEqual((result["state"], result["network_calls"]), ("completed", 0))
            self.assertEqual(result["report"]["passed"], count)
            checked = self.action("verify_implementation", change=change)
            path = self.checkout/("rule_"+name)
            for f in ["__init__.py","tests.py"]:
                self.assertEqual((path/f).read_text(), checked["files"][f])
            self.assertEqual(subprocess.check_output(["/usr/bin/python3","-B","-S","-m",
                "rule_"+name+".tests"], cwd=self.checkout, env={}, text=True, timeout=5).strip(),
                "PASS "+str(count))
        self.assertEqual(subprocess.check_output(["/usr/bin/python3","-B","-S","-c",
            "import rule_score,rule_slug_name; print(rule_score.apply(42),rule_slug_name.apply('New Entry'))"],
            cwd=self.checkout, env={}, text=True, timeout=5).strip(),"85 new-entry")
        self.assertEqual(self.action("implement", **args)["task"], task)
        events = [e for e in self.page()["events"] if e.get("task")==task]
        self.assertEqual([e["state"] for e in events], ["queued","running","completed"])
        self.assertEqual(events[-1]["tests_passed"],8)
        (self.checkout/"rule_score/tests.py").write_text("raise RuntimeError()")
        self.action("verify_implementation", 409, change=score)
        self.assertEqual(self.action("status", task=task)["state"],"completed")

    def test_implementation_conflicts(self):
        score, slug, third, fourth = self.publish_rules(self.score, self.slug,
            ("cancel","text reverse","abc, hi","cba, ih"),
            ("drift","numbers at least 0","1, -1","1, 0"))
        jobs = [self.action("implement", **self.plan(c))["task"] for c in (score,slug,third,fourth)]
        self.action("cancel", task=jobs[2])
        (self.checkout/"rule_score").symlink_to(self.base)
        (self.checkout/"openspec/changes/add-slug-name/design.md").write_text("drift")
        self.drain()
        self.start()
        self.login()
        self.assertEqual([self.action("status", task=t)["state"] for t in jobs],
                         ["interrupted","interrupted","cancelled","completed"])
        self.assertFalse((self.base/"tests.py").exists())
        self.assertFalse((self.checkout/"rule_slug_name").exists())
        self.assertFalse((self.checkout/"rule_cancel").exists())

    def test_rule_base(self):
        score, slug = self.publish_rules(self.score,self.slug)
        stale = self.plan(slug)
        task = self.action("implement", **self.plan(score))["task"]
        self.git("commit","--allow-empty","-qm","advance")
        self.action("implement",409,**stale)
        self.drain()
        self.start()
        self.login()
        self.assertEqual(self.action("status",task=task)["state"],"interrupted")
        self.assertFalse((self.checkout/"rule_score").exists())
        path = self.checkout/"rule_slug_name"
        path.mkdir()
        (path/"original").write_text("keep")
        self.action("plan",409,change=slug)
        self.assertEqual((path/"original").read_text(),"keep")

    def test_implementation_restart(self):
        change, = self.publish_rules(self.score)
        args = self.plan(change)
        job = self.action("implement", **args)["task"]
        self.stop(self.proc)
        self.sql("CREATE TRIGGER interrupt BEFORE UPDATE OF state ON assignment "
                 "WHEN NEW.state='completed' BEGIN SELECT RAISE(ABORT,'fixture'); END")
        proc = subprocess.run([self.projects_binary(),"--workspace-worker",self.project],
                              cwd=self.root, env={}, timeout=10, capture_output=True)
        self.assertNotEqual(proc.returncode, 0)
        path = self.checkout/"rule_score"
        identity = path.stat().st_ino
        self.sql("DROP TRIGGER interrupt")
        self.start()
        self.login()
        self.assertEqual(self.action("status",task=job)["state"],"running")
        self.drain()
        self.start()
        self.login()
        self.assertEqual(self.action("status",task=job)["state"],"completed")
        self.assertEqual(path.stat().st_ino, identity)
        self.assertEqual(self.action("implement", **args)["task"],job)

    def test_trash(self):
        delete = dict(kind="delete_project", project=self.child, name="Reading", expected=0)
        self.chat(delete, 403, **{"X-AtomOS-CSRF":"wrong"})
        for bad in [dict(project=self.project), dict(project=self.other), dict(name="Other"),
                    dict(expected=1), dict(permanent=True)]:
            self.chat({**delete, **bad}, 409)
        self.action("note", key=token(121), text="Preserve this note")
        self.action("check", task=token(122))
        self.chat(delete, 409)
        self.action("cancel", task=token(122))
        events = self.page()["events"]
        identity = self.checkout.stat().st_ino
        self.assertTrue(self.chat(delete)["deleted"])
        self.chat(delete, 409)
        self.stop(self.proc)
        self.start()
        self.login()
        index = self.chat(dict(kind="projects"))
        self.assertEqual([p["id"] for p in index["projects"]], [self.project])
        self.assertEqual(index["trash"][0]["id"], self.child)
        self.action("inspect", 409, offset=0)
        self.chat(dict(kind="conversation", project=self.child, action=dict(kind="page")), 409)
        self.chat(dict(kind="create", key=token(90), name="Reading"), 409)
        self.chat(dict(kind="create", key=token(123), name="Reading"), 409)
        self.chat(dict(delete, kind="restore_project"), 409)
        restore = dict(delete, kind="restore_project", expected=1)
        self.assertFalse(self.chat(restore)["deleted"])
        self.chat(restore, 409)
        self.chat(delete, 409)
        self.assertEqual(self.page()["events"], events)
        self.assertEqual(self.checkout.stat().st_ino, identity)
        listing = self.chat(dict(kind="projects"))
        self.assertEqual(listing["trash"], [])
        first, second = listing["projects"][:2]
        self.assertIsInstance(second["created_s"], int)
        self.assertIsInstance(events[-1]["recorded_s"], int)
        self.assertIsInstance(self.action("task_queue",offset=0)["items"][0]["created_s"],int)
        original = dict(delete,project=first["id"],name=first["name"],expected=first["revision"])
        self.assertTrue(self.chat(original)["deleted"])
        self.assertTrue(self.chat(dict(kind="projects"))["projects"][0]["last_project"])
        self.chat(dict(delete,expected=2),409)
        self.chat(dict(kind="conversation",project=self.project,action=dict(kind="page")),409)
        self.assertEqual(self.page()["events"],events)
        self.assertFalse(self.chat(dict(original,kind="restore_project",expected=1))["deleted"])
        self.assertEqual(self.chat(dict(kind="projects"))["projects"][0]["id"],self.project)

    def test_layout(self):
        partial = self.checkout/"openspec/changes/book-list"
        partial.mkdir(parents=True)
        (partial/"proposal.md").write_text("Read only")
        self.git("add", ".")
        self.git("commit", "-qm", "proposal")
        first = self.git("rev-parse", "HEAD")
        self.action("audit", task=token(71), commit=first)
        (partial/"tasks.md").write_text("- [ ] Read")
        self.git("add", ".")
        self.git("commit", "-qm", "tasks")
        second = self.git("rev-parse", "HEAD")
        self.action("audit", 409, task=token(72), commit=first)
        self.action("audit", task=token(72), commit=second)
        self.drain()
        self.start()
        self.login()
        self.assertEqual(self.action("status", task=token(71))["state"], "interrupted")
        result = self.action("status", task=token(72))
        self.assertEqual(result["commit"], second)
        self.assertEqual(result["audit"], dict(changes=1, baseline=0, incomplete=1,
            examples=[dict(change="book-list", missing=["design.md","spec delta"])]))

    def test_project_status(self):
        before = self.page()
        self.assertEqual(before["progress"], dict(saved_tasks=0, waiting_builds=0, github_linked=False, github=dict(linked=False)))
        self.action("check", task=token(93))
        self.assertTrue(self.page()["work_pending"])
        queue = lambda: self.action("task_queue", offset=0)["items"]
        self.assertEqual([(t["label"], t["state"]) for t in queue()], [("check_catalog", "queued")])
        self.assertEqual(self.action("task_queue", project=self.project, offset=0)["items"], [])
        self.action("task_queue", 409, offset=1)
        self.drain()
        self.start()
        self.login()
        self.assertEqual(queue()[0]["state"], "completed")
        page = self.page()
        self.assertFalse(page["work_pending"])
        self.assertEqual(page["progress"], before["progress"])
        events = [e for e in page["events"] if e.get("task") == token(93)]
        self.assertEqual([e["state"] for e in events], ["queued", "running", "completed"])
        self.assertTrue(all(e["operation"] == "check_catalog" for e in events))
        self.assertEqual(self.page()["head"], page["head"])

    def test_worker(self):
        change = token(91)
        note = self.action("note", key=token(92), text="Reading group access")
        fields = dict(change=change, source=note["cursor"], source_revision=note["revision"],
                      draft=spec["DRAFT"])
        self.action("save", 409, self.project, expected=0, **fields)
        self.action("save", expected=0, **fields)
        review = self.action("review", change=change)
        self.assertEqual(review["commit"], "unborn")
        fields["draft"] = dict(fields["draft"], objective="Offer remote attendance.")
        self.action("save", expected=1, **fields)
        self.action("assign", 409, change=change, target=review["target"])
        review = self.action("review", change=change)
        self.assertEqual(len(review["files"]), 4)
        self.assertEqual(self.action("draft", change=change)["revision"], 2)
        self.action("check", task=token(93))
        self.action("cancel", 409, self.project, task=token(93))
        self.assertEqual(self.action("cancel", task=token(93))["state"], "cancelled")
        legacy = dict(op="assignment", id=self.child, task=token(94))
        self.command(**legacy, action=dict(kind="submit", job=dict(operation="check_catalog")))
        self.action("status", 409, task=token(94))
        assign = dict(change=change, target=review["target"])
        job = self.action("assign", **assign)
        self.assertEqual(job["state"], "queued")
        self.assertEqual(self.action("assign", **assign)["task"], job["task"])
        self.drain()
        self.assertEqual(self.command(**legacy, action=dict(kind="status"))["state"], "queued")
        self.start()
        self.login()
        result = self.action("status", task=job["task"])
        self.assertEqual((result["state"], result["local_evidence"]), ("completed", "files_match"))
        self.assertTrue(any(e.get("task") == job["task"] for e in self.page()["events"]))
        proof = self.action("verify", change=change)
        self.assertEqual(proof["state"], "files_match")
        self.assertEqual(proof["files"], review["files"])
        for name, content in review["files"].items():
            self.assertEqual((self.checkout/review["directory"]/name).read_text(), content)
        subprocess.run([spec["CLI"], "validate", spec["NAME"], "--strict", "--no-interactive"],
                       cwd=self.checkout, check=True, timeout=20)
        (self.checkout/review["directory"]/"tasks.md").write_text("changed")
        self.action("verify", 409, change=change)


class Combo(web["WebSession"]):
    action = Work.action
    drain = Work.drain
    page = Work.page
    publish_rules = Work.publish_rules

    def check_workspace(self, proc):
        enable(self)
        super().check_workspace(proc)
        self.child = self.chat(dict(kind="projects"))["projects"][1]["id"]
        change, = self.publish_rules(Work.square)
        ref = self.child.encode()+token(310).encode()
        def control(body):
            return self.control(ref+body)

        def wait(phase):
            deadline = time.monotonic()+90
            while time.monotonic()<deadline:
                self.assertIsNone(proc.poll())
                value = control(b"status").split()
                if value[0] == phase:
                    return value
                self.assertIn(value[0], ("checking", "opening"))
                time.sleep(.4)
            self.fail("session deadline")

        self.assertEqual(control(b"unlock*\ndisposable sdk policy passphrase"), "checking")
        review = wait("review")
        self.assertGreater(int(review[2]),32)
        self.assertEqual(review[3],"21")
        self.assertEqual(control(b"approve"+review[1].encode()), "opening")
        wait("active")
        preview = self.action("proposal_preview", change=change)
        task = self.action("propose",change=change,**{k:preview[k] for k in ("target","epoch","grant")})["task"]
        self.stop(self.proc)
        # The broker receives the handoff even with the HTTPS process gone.
        deadline = time.monotonic()+60
        while time.monotonic()<deadline:
            req = dict(kind="work", project=self.child, action=dict(kind="status",task=task))
            reply = subprocess.check_output([self.projects_binary(),"--workspace",self.project],
                cwd=self.root,env={},input=json.dumps(req)+"\n",text=True,timeout=8)
            if json.loads(reply)["result"]["state"]=="queued":
                break
            time.sleep(.4)
        else:
            self.fail("proposal not queued")
        self.start()
        self.login()
        self.drain()
        self.start()
        self.login()
        result = self.action("status",task=task)
        self.assertEqual(result["report"]["passed"],3)
        self.action("verify_proposal",change=change)
        # A subsequent ordinary chat must retain only the earlier ordinary pair.
        action = dict(kind="ask",grant=preview["grant"],text="After?",key=token(321))
        self.chat(dict(kind="conversation",project=self.child,action=action))
        deadline = time.monotonic()+60
        while time.monotonic()<deadline:
            page = self.page()
            if page["chat_session"]["phase"]=="ready" and page["events"][-1].get("text")=="Azure":
                break
            time.sleep(.4)
        self.assertEqual(page["events"][-1]["text"],"Azure")
        self.assertEqual(page["chat_session"]["remaining"],int(review[2])-2)
        self.chat(dict(kind="conversation",project=self.child,action=dict(kind="stop_session",grant=preview["grant"])))


def load_tests(loader, tests, pattern):
    return unittest.TestSuite([Work("test_application"), Work("test_application_scope"), Work("test_application_drift"), Work("test_plan_without_questions"), Work("test_discussion"), Work("test_assisted_plan"), Work("test_project_thread"), Work("test_planning_dialogue"), Work("test_outline"), Work("test_project_readme"), Work("test_local_commit"), Work("test_commit_drift"), Work("test_commit_codex"), Work("test_commit_recovery"), Work("test_commit_reuse"), Work("test_commit_boundary"), Work("test_project_disclosure"), Work("test_edit_prior_proposal"), Work("test_edit_tracked"), Work("test_edit_conflicts"), Work("test_edit_proposal"), Work("test_edit_recovery"), Work("test_proposals"), Work("test_proposal_stop_and_drift"), Work("test_inspection"), Work("test_layout"), Work("test_project_status"), Work("test_worker"), Work("test_trash"), Work("test_implement"), Work("test_implementation_conflicts"), Work("test_implementation_restart"), Work("test_rule_base"), Combo("test_workspace")])


if __name__ == "__main__":
    unittest.main()
