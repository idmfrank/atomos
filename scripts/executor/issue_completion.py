"""Reconcile one completed private inbox request. No project or vault access."""
import json

import issue_discovery as discovery
from issue_intake import require, unique


def enabled(cfg, number):
    rule = cfg.get("close_completed", False)
    if rule is False or cfg.get("replies") is not True:
        return False
    require(type(rule) is dict and rule.keys() == {"after_issue"}
            and type(rule["after_issue"]) is int and 0 <= rule["after_issue"] < 2**63)
    return discovery.numeric(number) and number > rule["after_issue"]


def scope(cfg):
    return discovery.digest(json.dumps(cfg, sort_keys=True))


def enqueue(cfg, state, issue, comment, marker=None):
    number = issue["number"]
    if not enabled(cfg, number):
        return
    key = "close:" + str(issue["id"])
    if state.get(key):
        return
    # Only invoked after matching a fixed bot reply. Never journal the text.
    record = dict(number=number, issue=issue["id"], actor=issue["user"]["id"],
                  revision=discovery.digest(issue["body"]), marker=marker,
                  reply=comment["id"], digest=discovery.digest(comment["body"].replace("\r\n","\n")),
                  posted=comment["created_at"], status="waiting", scope=scope(cfg))
    require(all(discovery.numeric(record[k]) for k in ("issue","actor","reply")))
    state.reserve(key, record)


def revision(text):
    data = json.loads(text, object_pairs_hook=unique)
    return discovery.digest(json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False))


def same_issue(cfg, record, issue):
    base = "https://api.github.com/repos/" + cfg["repository"]
    return ("pull_request" not in issue and issue.get("id") == record["issue"]
            and issue.get("repository_url") == base and issue.get("number") == record["number"]
            and issue.get("url") == base + "/issues/%d" % record["number"]
            and (issue.get("user") or {}).get("id") == record["actor"] in cfg["submitters"]
            and record["actor"] != cfg["bot"] and isinstance(issue.get("body"), str)
            and discovery.digest(issue["body"]) == record["revision"])


def verified(cfg, record, issue, comments, proof):
    if not (same_issue(cfg, record, issue) and issue.get("state") == "open"
            and issue.get("updated_at") == record["posted"] and isinstance(record["posted"], str)
            and 0 < len(comments) <= 30 and issue.get("comments") == len(comments)):
        return False
    last = comments[-1]
    if not (last.get("id") == record["reply"] and last.get("issue_url") == issue["url"]
            and last.get("created_at") == last.get("updated_at") == record["posted"]
            and (last.get("user") or {}).get("id") == cfg["bot"]
            and discovery.digest((last.get("body") or "").replace("\r\n","\n")) == record["digest"]):
        return False
    if record["marker"] is None:
        return discovery.query(issue["body"])
    if record["actor"] != proof["actor"] or revision(issue["body"]) != proof["revision"]:
        return False
    for cid, digest in proof["answers"]:
        if not any(c.get("id") == cid and c.get("issue_url") == issue["url"]
                   and (c.get("user") or {}).get("id") == record["actor"]
                   and revision(c["body"]) == digest for c in comments):
            return False
    return True


def reconcile(cfg, reconnect, catalog, state):
    if not enabled(cfg, 2**63 - 1):
        return
    # Scan one candidate per idle poll. A long-running project cannot starve others.
    row = state.db.execute(
        "SELECT rowid,k,v FROM poll WHERE k LIKE 'close:%' AND "
        "json_extract(v,'$.status') IN ('waiting','attempted') "
        "ORDER BY rowid<=?,rowid LIMIT 1", (int(state.get("close_cursor") or 0),)
    ).fetchone()
    if not row:
        return
    cursor, key, raw = row
    state.put("close_cursor", cursor)
    record = json.loads(raw)

    def finish(status):
        if state.claim(key, raw, dict(record, status=status)) and status == "held":
            print("Inbox close held. Check the private issue and receipts.", flush=True)

    number = record["number"]
    if record["scope"] != scope(cfg) or not enabled(cfg, number):
        return finish("held")
    path = "/issues/%d" % number

    def confirm(item):
        return (same_issue(cfg, record, item) and item.get("state") == "closed"
                and item.get("state_reason") == record["reason"])

    if record["status"] == "attempted":
        return finish("closed" if confirm(reconnect()(path)[0]) else "held")

    def evidence():
        if record["marker"] is None:
            return {"state":"completed"}
        return catalog(dict(kind="completion", issue=record["issue"], number=number, marker=record["marker"]))

    proof = evidence()
    if proof["state"] == "waiting":
        return
    if proof["state"] not in ("completed", "not_planned"):
        return finish("held")
    call = reconnect()
    comments = call(path + "/comments?per_page=30")[0]
    issue = call(path)[0]
    try:
        valid = verified(cfg, record, issue, comments, proof)
    except (KeyError, TypeError, ValueError, RecursionError):
        valid = False
    if not valid or evidence() != proof:
        return finish("held")
    record.update(status="attempted", reason=proof["state"])
    if not state.claim(key, raw, record):
        return
    raw = json.dumps(record)
    response = call(path, close_reason=record["reason"])[0]
    finish("closed" if confirm(response) and confirm(call(path)[0]) else "held")
