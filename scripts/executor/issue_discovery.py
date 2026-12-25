"""Private inbox discovery protocol. No credentials, persistence or network access."""
from dataclasses import dataclass
import hashlib
import json
import re

from issue_intake import group, plain, require, unique

QUERY = '{"version":1,"kind":"list_projects"}'
LIMIT = 16384
PREFIX = "~~~json\n"
SUFFIX = "\n~~~"


def numeric(value):
    return type(value) is int and 0 < value < 2**63


def identifier(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{32}", value) is not None


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def query(text):
    if not isinstance(text, str) or not 0 < len(text.encode()) <= 8192:
        return False
    try:
        fields = json.loads(text, object_pairs_hook=unique)
        return fields == {"version": 1, "kind": "list_projects"} and type(fields["version"]) is int
    except (ValueError, RecursionError):
        return False


def correlation(repo, issue, number, author, text):
    require(all(map(numeric, (repo, issue, number, author))) and query(text))
    revision = digest(text)
    receipt = digest(f"list-projects-v1:{repo}:{issue}:{number}:{author}:{revision}")
    return dict(version=1, kind="project_list", issue=issue, number=number,
                revision=revision, receipt=receipt)


def validate(result):
    require(type(result) is dict and result.keys() == {"total", "pages"})
    count, pages = result["total"], result["pages"]
    require(type(count) is int and 0 <= count <= 32)
    require(type(pages) is list and len(pages) == max(1, (count + 7) // 8))
    ids = []
    for index, page in enumerate(pages):
        require(type(page) is list and len(page) == min(8, count - 8 * index))
        for row in page:
            require(type(row) is dict and row.keys() == {"name", "id"})
            require(identifier(row["id"]))
            plain(row["name"], 64)
            ids.append(row["id"])
    require(ids == sorted(set(ids)))
    return ids


def render(header, result):
    validate(result)
    # Never interpolate untrusted names in Markdown or a comment marker.
    data = json.dumps(dict(header, **result), ensure_ascii=True, sort_keys=True, separators=(",", ":"))
    for char in "@#<>~\x60":
        data = data.replace(char, "\\u%04x" % ord(char))
    body = PREFIX + data + SUFFIX
    require(len(body) <= LIMIT)
    return body


def read_choices(policy, issue, number, author, text, comment, issue_url):
    """Caller supplies the current trusted issue metadata and raw GitHub comment."""
    require(author in policy.submitters and author != policy.adapter)
    require(re.fullmatch(r"https://api\.github\.com/repos/[A-Za-z0-9-]+/[A-Za-z0-9_.-]+/issues/[1-9][0-9]*", issue_url))
    header = correlation(policy.repository, issue, number, author, text)
    require(comment["issue_url"] == issue_url and issue_url.endswith("/issues/" + str(number)))
    require(numeric(comment["user"]["id"]) and comment["user"]["id"] == policy.adapter)
    body = comment["body"].replace("\r\n", "\n")
    require(len(body) <= LIMIT and body.startswith(PREFIX) and body.endswith(SUFFIX))
    data = json.loads(body[len(PREFIX):-len(SUFFIX)], object_pairs_hook=unique)
    result = dict(total=data["total"], pages=data["pages"])
    require(body == render(header, result))
    return tuple((row["id"], row["name"]) for page in result["pages"] for row in page)


@dataclass(frozen=True)
class PendingTask:
    """Requester-only state. No automatic selection, inference or external effects."""
    fields: str

    @classmethod
    def prepare(cls, intent, constraints, tasks, checks, *, verified_id=None):
        # Freeze the task before asking. Only the trusted caller can supply a
        # known destination. Never treat a name or an arbitrary ID as verified.
        plain(intent)
        group(constraints, 8)
        group(tasks, 12)
        group(checks, 8, 1)
        fields = json.dumps(dict(version=1, kind="create_task", intent=intent,
                                 constraints=constraints, tasks=tasks, checks=checks),
                            ensure_ascii=False, separators=(",", ":"), allow_nan=False)
        pending = cls(fields)
        if verified_id is not None:
            return pending._task(verified_id)
        return pending

    @property
    def lookup(self):
        """The only issue body ready to submit while this task is pending."""
        return QUERY

    def _task(self, target):
        require(identifier(target))
        body = json.dumps(dict(json.loads(self.fields, object_pairs_hook=unique), project_id=target),
                          ensure_ascii=False, separators=(",", ":"))
        require(len(body.encode()) <= 8192)
        return body

    def select(self, policy, issue, number, author, text, comment, issue_url, *, confirmed_id):
        choices = read_choices(policy, issue, number, author, text, comment, issue_url)
        require(identifier(confirmed_id) and confirmed_id in dict(choices), "review")
        return self._task(confirmed_id)
