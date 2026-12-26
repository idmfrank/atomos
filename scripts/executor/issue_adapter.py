"""Private issues only. The poller has no project, vault, Git or publication access."""
import email.utils
import http.client
import json
import os
from pathlib import Path
import random
import re
import socket
import sqlite3
import ssl
import tempfile
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from github_publish import app_jwt
import issue_discovery as discovery
import issue_completion as completion
from issue_intake import Enrollment, Origin, Question, parse


def require(ok):
    if not ok:
        raise ValueError("inbox unavailable")


def permissions(p):
    require(p.get("issues") == "write" and p.get("metadata", "read") == "read"
            and set(p) <= {"issues", "metadata"})


class Backoff(Exception):
    pass


def api(path, bearer, body=None, tag=None, *, close_reason=None):
    method = "GET" if body is None else "POST"
    if close_reason is not None:
        require(body is None and tag is None and close_reason in ("completed", "not_planned")
                and re.fullmatch(r"/repos/[A-Za-z0-9-]+/[A-Za-z0-9_.-]+/issues/[1-9][0-9]*", path))
        method = "PATCH"
        body = dict(state="closed", state_reason=close_reason)
    con = http.client.HTTPSConnection("api.github.com", timeout=10, context=ssl.create_default_context())
    try:
        headers = {"Accept":"application/vnd.github+json", "User-Agent":"AtomOS-Inbox",
                   "Authorization":"Bearer " + bearer, "X-GitHub-Api-Version":"2026-03-10"}
        if tag:
            headers["If-None-Match"] = tag
        if body is not None:
            headers["Content-Type"] = "application/json"
        con.request(method, path,
                    None if body is None else json.dumps(body), headers)
        res = con.getresponse()
        if res.status in (403,429):
            reset = int(res.getheader("X-RateLimit-Reset","0"))
            retry = res.getheader("Retry-After","60")
            until = time.time()+int(retry) if retry.isdigit() else email.utils.parsedate_to_datetime(retry).timestamp()
            raise Backoff(max(reset,until,time.time()+60))
        if res.status == 304 and tag:
            return None, tag
        require(res.status == (201 if method == "POST" else 200))
        raw = res.read(524289)
        require(len(raw) <= 524288)
        return json.loads(raw), res.getheader("ETag")
    finally:
        con.close()


def private_repo(cfg, meta):
    return (meta["id"] == cfg["repo"] and meta["owner"]["id"] == cfg["owner"]
            and meta["private"] is True and meta["full_name"] == cfg["repository"]
            and meta["has_issues"] is True and not meta["archived"] and not meta["disabled"])


def connect(cfg, key, *, verify_sender=False):
    slug = cfg["repository"]
    require(re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9_.-]+",slug) and ".." not in slug)
    jwt = app_jwt(cfg,key)
    installations = api("/app/installations?per_page=2",jwt)[0]
    require(len(installations)==1)
    if cfg.get("discovery") or cfg.get("close_completed"):
        # A stale registration or misconfigured bot must never publish names.
        require(all(discovery.numeric(cfg[k]) for k in ("owner","repo","installation","app_id","bot")))
    inst = installations[0]
    require(inst["app_id"]==cfg["app_id"] and inst["id"]==cfg["installation"]
            and inst["repository_selection"]=="selected" and inst.get("suspended_at") is None
            and inst["account"]["id"]==cfg["owner"])
    permissions(inst["permissions"])
    # Check the installation's full scope before narrowing a delivery token.
    scope = api("/app/installations/%d/access_tokens" % cfg["installation"],jwt,
                {"permissions":{"issues":"read"}})[0]
    listing = api("/installation/repositories?per_page=2",scope["token"])[0]
    require(listing["total_count"] == 1 and len(listing["repositories"]) == 1
            and listing["repositories"][0]["id"] == cfg["repo"]
            and listing["repositories"][0]["private"] is True)
    reply = api("/app/installations/%d/access_tokens" % cfg["installation"],jwt,
                {"repository_ids":[cfg["repo"]],"permissions":{"issues":"write"}})[0]
    permissions(reply["permissions"])
    token=reply["token"]
    if (cfg.get("discovery") or cfg.get("close_completed")) and verify_sender:
        slug_id = inst["app_slug"]
        require(re.fullmatch("[A-Za-z0-9-]{1,100}",slug_id))
        bot = api("/users/" + slug_id + "%5Bbot%5D", token)[0]
        require(bot["type"] == "Bot" and bot["id"] == cfg["bot"]
                and bot["login"] == slug_id + "[bot]")

    def call(path, **kw):
        return api("/repos/"+slug+path,token,**kw)

    meta=call("")[0]
    require(private_repo(cfg, meta))
    return call


def rpc(frame):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(8)
        sock.connect(os.environ["INBOX_SOCKET"])
        sock.sendall(json.dumps(frame,ensure_ascii=False).encode())
        sock.shutdown(socket.SHUT_WR)
        data=sock.makefile("rb").read(8193)
        require(0<len(data)<=8192)
        return json.loads(data)


def process(cfg, issue, call, catalog, comment=None):
    if ("pull_request" in issue or issue["state"]!="open"
            or issue["repository_url"]!="https://api.github.com/repos/"+cfg["repository"]):
        return
    policy=Enrollment(cfg["repo"],cfg["installation"],cfg["bot"],frozenset(cfg["submitters"]))
    if not issue.get("user") or issue["user"]["id"] not in policy.submitters or issue["user"]["id"]==policy.adapter:
        return
    item=comment or issue
    if not item.get("user"):
        return
    fact=Origin(policy.repository,policy.installation,True,issue["id"],item["user"]["id"],
                False,comment["id"] if comment else None)
    if fact.author not in policy.submitters or fact.author==policy.adapter:
        return
    data=(item.get("body") or "").encode()
    if not 0<len(data)<=8192:
        return
    pending=None
    if comment:
        p=catalog(dict(kind="question",issue=fact.issue))["question"]
        if not p:
            return
        pending=Question(policy.repository,fact.issue,**p)
    try:
        parsed=json.loads(data)
        target=parsed.get("project_id") if isinstance(parsed,dict) else None
        # The private catalog makes the authoritative active membership check
        # under its lock on every import and again before adoption.
        draft=parse(policy,fact,data,active_projects=(target,),pending=pending)
    except (ValueError,TypeError,RecursionError):
        return
    frame=dict(issue=fact.issue,number=issue["number"],actor=fact.author,revision=draft.digest)
    if comment:
        return catalog(dict(frame,kind="reply",body=draft.text,question=pending.reference,comment=fact.comment))
    lines=[draft.text]
    for label,values in (("Constraint",draft.constraints),("Task",draft.tasks),("Check",draft.checks)):
        lines.extend(label+": "+item for item in values)
    return catalog(dict(frame,kind="add",body="\n".join(lines),name=draft.name,project=draft.project))


def message(row):
    tag=row["marker"]
    require(re.fullmatch("[a-f0-9]{64}",tag))
    text={"received":"Received for local review.","dismissed":"Dismissed in local review.",
          "accepted":"Accepted into the project conversation.",
          "question":"What additional requirement or example should we consider?"}[row["status"]]
    if row["status"]=="question":
        require(re.fullmatch("[a-f0-9]{32}",row["question"]))
        text+=' Reply with JSON only.\n'+json.dumps(dict(version=1,question=row["question"],answer="Your answer"))
    return text+"\n\n<!-- atomos-inbox-"+tag+" -->"


def deliver(cfg,call,catalog,state):
    row=catalog({"kind":"pending"})["next"]
    if not row:
        return False
    base="/issues/%d" % row["number"]
    item=call(base)[0]
    require(item["repository_url"]=="https://api.github.com/repos/"+cfg["repository"]
            and item["number"]==row["number"] and item["id"]==row["issue"] and "pull_request" not in item
            and item["user"]["id"] in cfg["submitters"] and item["state"]=="open")
    tag=row["marker"]
    body=message(row)
    def match(c):
        return (c.get("user",{}).get("id")==cfg["bot"]
                and c.get("issue_url")=="https://api.github.com/repos/"+cfg["repository"]+base
                and (c.get("body") or "").replace("\r\n","\n")==body)
    if state.get("attempt:"+tag):
        comments=call(base+"/comments?per_page=30")[0]
        reply = next((c for c in comments if match(c)), None)
        if reply is None:
            return True  # ambiguous post: never repeat it
    else:
        # Pin the current revision immediately before a single external write.
        require(catalog({"kind":"pending"})["next"]==row)
        state.put("attempt:"+tag,"1")
        reply = call(base+"/comments",body={"body":body})[0]
        require(match(reply))
    if row["status"] in ("accepted","dismissed"):
        completion.enqueue(cfg,state,item,reply,tag)
    catalog(dict(kind="sent",marker=tag))
    return True



def lookup_key(cfg, issue):
    """Only new, enrolled, open issue bodies can request one lookup."""
    setting = cfg.get("discovery", False)
    if setting is False or cfg.get("replies") is not True:
        return None
    require(type(setting) is dict and setting.keys() == {"anchor", "after_issue"}
            and discovery.identifier(setting["anchor"])
            and type(setting["after_issue"]) is int and 0 <= setting["after_issue"] < 2**63)
    base = "https://api.github.com/repos/" + cfg["repository"]
    actor = (issue.get("user") or {}).get("id")
    number = issue.get("number")
    if not (discovery.numeric(number) and number > setting["after_issue"]
            and issue.get("repository_url") == base and issue.get("url") == base + f"/issues/{number}"
            and issue.get("state") == "open" and "pull_request" not in issue
            and discovery.numeric(actor) and actor in cfg["submitters"] and actor != cfg["bot"]
            and discovery.numeric(issue.get("id")) and discovery.query(issue.get("body"))):
        return None
    require(all(discovery.numeric(cfg[k]) for k in ("owner", "repo", "app_id", "installation", "bot"))
            and all(map(discovery.numeric, cfg["submitters"])))
    return discovery.correlation(cfg["repo"], issue["id"], number, actor, issue["body"])


def remember(cfg, issue, state):
    header = lookup_key(cfg, issue)
    if not header:
        return
    # The journal never holds names, project IDs or the pending task.
    key = "discovery:" + str(header["issue"])
    if state.get(key):
        return
    scope = discovery.digest(json.dumps(cfg, sort_keys=True))
    state.reserve(key, dict(status="queued", scope=scope, number=header["number"],
                            receipt=header["receipt"]))


def resolve(cfg, reconnect, catalog, state):
    if not cfg.get("discovery") or cfg.get("replies") is not True:
        return False
    row = state.db.execute(
        "SELECT k,v FROM poll WHERE k LIKE 'discovery:%' AND "
        "json_extract(v,'$.status') IN ('queued','attempted') ORDER BY rowid LIMIT 1"
    ).fetchone()
    if not row:
        return False
    key, raw = row
    record = json.loads(raw)

    def finish(status):
        state.put(key, json.dumps(dict(record, status=status)))
        if status == "held":
            print("Project lookup held. Review private delivery receipts. No retry.", flush=True)
        return True

    if record["scope"] != discovery.digest(json.dumps(cfg, sort_keys=True)):
        return finish("held")
    path = "/issues/%d" % record["number"]
    call = reconnect()
    issue = call(path)[0]
    header = lookup_key(cfg, issue)
    if not header or header["receipt"] != record["receipt"]:
        return finish("held")

    def matches(comment):
        user = comment.get("user") or {}
        body = comment.get("body")
        return (discovery.numeric(user.get("id")) and user["id"] == cfg["bot"]
                and comment.get("issue_url") == issue["url"] and isinstance(body, str)
                and discovery.digest(body.replace("\r\n", "\n")) == record["digest"])

    if record["status"] == "attempted":
        # A missing, edited or buried comment is an uncertain outcome.
        comments = call(path + "/comments?per_page=30")[0]
        reply = next((c for c in comments if matches(c)), None)
        if reply is None:
            return finish("held")
        completion.enqueue(cfg,state,issue,reply)
        return finish("sent")

    frame = dict(kind="list_projects", anchor=cfg["discovery"]["anchor"],
                 repo=cfg["repo"], repository=cfg["repository"])
    body = discovery.render(header, catalog(frame))
    # Repeat the private repository and exact issue checks after the read.
    meta = call("")[0]
    require(private_repo(cfg, meta))
    latest = call(path)[0]
    if lookup_key(cfg, latest) != header or latest.get("updated_at") != issue.get("updated_at"):
        return finish("held")
    record.update(status="attempted", digest=discovery.digest(body))
    # Commit before the POST. Only the winner may send, even across processes.
    if not state.claim(key, raw, record):
        return True
    comment = call(path + "/comments", body={"body": body})[0]
    if not matches(comment):
        return finish("held")
    completion.enqueue(cfg,state,latest,comment)
    return finish("sent")


class State:
    def __init__(self,path):
        self.db=sqlite3.connect(path)
        self.db.execute("CREATE TABLE IF NOT EXISTS poll(k TEXT PRIMARY KEY,v TEXT NOT NULL)")

    def reserve(self, key, record):
        with self.db:
            prefix = key.split(":")[0]
            limit = {"discovery":2048, "close":4096}[prefix]
            require(self.db.execute("SELECT count(*) FROM poll WHERE k LIKE ?", (prefix+":%",)).fetchone()[0] < limit)
            self.db.execute("INSERT OR IGNORE INTO poll VALUES(?,?)", (key, json.dumps(record)))

    def claim(self, key, expected, record):
        with self.db:
            return self.db.execute("UPDATE poll SET v=? WHERE k=? AND v=?",
                                   (json.dumps(record), key, expected)).rowcount == 1

    def get(self,k):
        row=self.db.execute("SELECT v FROM poll WHERE k=?",(k,)).fetchone()
        return row[0] if row else None

    def put(self,k,v):
        with self.db:
            self.db.execute("INSERT OR REPLACE INTO poll VALUES(?,?)",(k,str(v)))


def tick(cfg,call,catalog,state,*,reconnect=None):
    require(catalog({"kind":"check"})=={"active":True})
    for comments in (False,True):
        route="/issues/comments" if comments else "/issues"
        page=int(state.get(route) or "1")
        url=route+"?sort=updated&direction=desc&per_page=5&page="+str(page)
        if not comments:
            url+="&state=open"
        entries,etag=call(url,tag=state.get("etag:"+url) if page==1 else None)
        if entries is None:
            continue
        require(isinstance(entries,list) and len(entries)<=5)
        for entry in entries:
            if comments:
                if not entry.get("user") or entry["user"]["id"] not in cfg["submitters"]:
                    continue
                prefix="https://api.github.com/repos/"+cfg["repository"]
                path=entry["issue_url"].removeprefix(prefix)
                if not re.fullmatch(r"/issues/[1-9][0-9]{0,16}",path):
                    continue
                issue=call(path)[0]
                if issue.get("url")!=entry["issue_url"]:
                    continue
                if discovery.query(issue.get("body")) or state.get("discovery:" + str(issue["id"])):
                    continue
                process(cfg,issue,call,catalog)
                process(cfg,issue,call,catalog,entry)
            else:
                if discovery.query(entry.get("body")):
                    remember(cfg,entry,state)
                    continue
                if not state.get("discovery:" + str(entry["id"])):
                    process(cfg,entry,call,catalog)
        # Complete a bounded scan before enabling conditional first-page reads.
        state.put(route,page+1 if len(entries)==5 else 1)
        if page==1:
            state.put("etag:"+url,etag if etag and len(entries)<5 else "")
    if cfg.get("discovery") and cfg["replies"] is True:
        require(callable(reconnect))
        if resolve(cfg,reconnect,catalog,state):
            return
    if cfg["replies"] and not deliver(cfg,call,catalog,state):
        completion.reconcile(cfg,reconnect,catalog,state)


def main():
    if "CREDENTIALS_DIRECTORY" not in os.environ:
        return
    cred=Path(os.environ["CREDENTIALS_DIRECTORY"])
    cfg=json.loads((cred/"policy").read_bytes())
    state=State(Path(os.environ["STATE_DIRECTORY"])/"poll.db")
    if float(state.get("next") or 0)>time.time():
        return
    try:
        registration=json.loads((cred/"registration").read_bytes())
        require(registration["app_id"] == cfg["app_id"])
        with tempfile.TemporaryDirectory() as tmp:
            key=Path(tmp)/"signing.pem"
            key.write_text(registration["key"])
            call=connect(cfg,key)
            tick(cfg,call,rpc,state,reconnect=lambda: connect(cfg,key,verify_sender=True))
        state.put("fail",0)
    except Exception as e:
        failures=min(7,int(state.get("fail") or 0)+1)
        state.put("fail",failures)
        pause=e.args[0] if isinstance(e,Backoff) else time.time()+30*(2**failures)
        state.put("next",pause+random.randrange(5,30))
        print("Inbox paused. Check access, pending receipts and rate limits.",flush=True)
        sys.exit(1)


if __name__=="__main__":
    main()
