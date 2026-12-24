"""No repository or credential required."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from issue_intake import Enrollment, Origin, Question, Refused, parse

PROJECT = "1"*32
SCOPE = Enrollment(12, 34, 5, frozenset({8}))
SOURCE = Origin(12, 34, True, 17, 8, False)
NEW = dict(version=1, kind="create_project", name="Register", intent="Track loans",
           tasks=["Record", "Return"], constraints=[], checks=["Return clears the loan"])
TASK = dict(NEW, kind="create_task", project_id=PROJECT)
del TASK["name"]


class Intake(unittest.TestCase):
    def read(self, body=NEW, origin=SOURCE, policy=SCOPE, **options):
        raw = body if isinstance(body, bytes) else json.dumps(body).encode()
        return parse(policy, origin, raw, active_projects={PROJECT}, **options)

    def test_optional_and_instance_scoped(self):
        with self.assertRaisesRegex(Refused, "disabled"):
            self.read(policy=None)
        for fields in (dict(private=False), dict(repository=22), dict(author=99),
                       dict(author=5), dict(author=True), dict(installation=2), dict(pull_request=True)):
            with self.assertRaisesRegex(Refused, "untrusted"):
                self.read(origin=replace(SOURCE, **fields))
        self.assertEqual(self.read(policy=replace(SCOPE, repository=22),
                                   origin=replace(SOURCE, repository=22)).name, "Register")

    def test_revisions_and_routing(self):
        draft = self.read()
        self.assertIsNone(draft.project)
        self.assertEqual(draft.tasks, ("Record", "Return"))
        self.assertEqual(draft, self.read(dict(reversed(list(NEW.items())))))
        self.assertNotEqual(draft.digest, self.read(dict(NEW, intent="A revision")).digest)
        self.assertEqual(self.read(TASK).project, PROJECT)
        with self.assertRaisesRegex(Refused, "review"):
            self.read(dict(TASK, project_id="2"*32))
        self.assertEqual(self.read(dict(TASK, intent="Run a command")).text, "Run a command")

    def test_reject_invalid_data(self):
        for bad in (b'x'*8193, b'[', b'\xff', b'{"version":1,"version":1}', b'['*5000,
                    dict(NEW, name="\ud800"), dict(NEW, checks=[]), dict(NEW, tasks=["x"]*13),
                    dict(NEW, intent="a"*241), dict(NEW, version=True), dict(NEW, name="../\nx"),
                    dict(NEW, execute=True), dict(TASK, name="x"), dict(NEW, kind="publish")):
            with self.assertRaises(Refused):
                self.read(bad)

    def test_answer_must_match_pending_question(self):
        question = Question(12, 17, self.read().digest, "q7")
        reply = dict(version=1, question="q7", answer="Date only")
        origin = replace(SOURCE, comment=73)
        result = self.read(reply, origin, pending=question)
        self.assertEqual(result.reply_to, question)
        self.assertEqual(result.origin.comment, 73)
        for pending in (None, replace(question, repository=99), replace(question, issue=18),
                        replace(question, reference="q8")):
            with self.assertRaises(Refused):
                self.read(reply, origin, pending=pending)
        with self.assertRaises(Refused):
            self.read(NEW, origin, pending=question)


if __name__ == "__main__":
    unittest.main()
