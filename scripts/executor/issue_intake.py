"""Optional private issue intake. Validate trusted adapter facts and untrusted bodies.
No GitHub client, network, persistence, assignment or acknowledgment in this module.
"""
from dataclasses import dataclass
import hashlib
import json
import re


@dataclass(frozen=True)
class Enrollment:
    repository: int
    installation: int
    adapter: int
    submitters: frozenset[int]


@dataclass(frozen=True)
class Origin:
    repository: int
    installation: int
    private: bool
    issue: int
    author: int
    pull_request: bool
    comment: int | None = None


@dataclass(frozen=True)
class Question:
    repository: int
    issue: int
    revision: str
    reference: str


@dataclass(frozen=True)
class Draft:
    origin: Origin
    digest: str
    kind: str
    text: str
    project: str | None = None
    name: str | None = None
    constraints: tuple[str, ...] = ()
    tasks: tuple[str, ...] = ()
    checks: tuple[str, ...] = ()
    reply_to: Question | None = None


class Refused(ValueError):
    """Fixed local status only. Never reflect arbitrary input into a comment."""


def require(ok, state="invalid"):
    if not ok:
        raise Refused(state)


def unique(pairs):
    value = dict(pairs)
    require(len(pairs) == len(value))
    return value


def plain(text, limit=240):
    require(isinstance(text, str) and text.strip() == text and text.isprintable())
    require(0 < len(text.encode()) <= limit)
    return text


def group(items, limit, minimum=0):
    require(type(items) is list and minimum <= len(items) <= limit)
    return tuple(plain(item) for item in items)


def parse(policy, origin, raw, *, active_projects, pending=None):
    """Caller supplies the verified origin and current scoped catalog snapshot."""
    require(policy is not None, "disabled")
    ids = (origin.repository, origin.installation, origin.author, origin.issue,
           policy.repository, policy.installation, policy.adapter, *policy.submitters)
    require(all(type(i) is int and 0 < i < 2**63 for i in ids), "untrusted")
    require(origin.private is True and origin.pull_request is False
            and origin.repository == policy.repository
            and origin.installation == policy.installation
            and origin.author != policy.adapter and origin.author in policy.submitters,
            "untrusted")
    require(type(raw) is bytes and 0 < len(raw) <= 8192)
    try:
        data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
        require(type(data) is dict and type(data.get("version")) is int and data["version"] == 1)
        canonical = json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        digest = hashlib.sha256(canonical).hexdigest()
        if origin.comment is not None:
            require(type(origin.comment) is int and 0 < origin.comment < 2**63)
            require(data.keys() == {"version", "question", "answer"})
            require(pending is not None and origin.repository == pending.repository
                    and origin.issue == pending.issue and pending.reference == plain(data["question"], 64)
                    and re.fullmatch("[0-9a-f]{64}", pending.revision), "review")
            return Draft(origin, digest, "clarification", plain(data["answer"]), reply_to=pending)
        kind = data.get("kind")
        require(kind in ("create_project", "create_task"))
        target = "name" if kind == "create_project" else "project_id"
        require(data.keys() == {"version", "kind", target, "intent", "tasks", "checks", "constraints"})
        if target == "project_id":
            project = plain(data[target], 32)
            require(re.fullmatch("[0-9a-f]{32}", project) and project in active_projects, "review")
            name = None
        else:
            name, project = plain(data[target], 64), None
        return Draft(origin, digest, kind, plain(data["intent"]), project, name,
                     group(data["constraints"], 8), group(data["tasks"], 12),
                     group(data["checks"], 8, 1))
    except Refused:
        raise
    except (ValueError, RecursionError, TypeError):
        raise Refused("invalid") from None
