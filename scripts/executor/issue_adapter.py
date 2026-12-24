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
from issue_intake import Enrollment, Origin, Question, parse


def require(ok):
    if not ok:
        raise ValueError("inbox unavailable")


def permissions(p):
    require(p.get("issues") == "write" and p.get("metadata", "read") == "read"
            and set(p) <= {"issues", "metadata"})


class Backoff(Exception):
    pass


def api(path, bearer, body=None, tag=None):
    con = http.client.HTTPSConnection("api.github.com", timeout=10, context=ssl.create_default_context())
    try:
        headers = {"Accept":"application/vnd.github+json", "User-Agent":"AtomOS-Inbox",
                   "Authorization":"Bearer " + bearer, "X-GitHub-Api-Version":"2026-03-10"}
        if tag:
            headers["If-None-Match"] = tag
        if body is not None:
            headers["Content-Type"] = "application/json"
        con.request("GET" if body is None else "POST", path,
                    None if body is None else json.dumps(body), headers)
        res = con.getresponse()
        if res.status in (403,429):
            reset = int(res.getheader("X-RateLimit-Reset","0"))
            retry = res.getheader("Retry-After","60")
            until = time.time()+int(retry) if retry.isdigit() else email.utils.parsedate_to_datetime(retry).timestamp()
            raise Backoff(max(reset,until,time.time()+60))
        if res.status == 304 and tag:
            return None, tag
        require(res.status == (200 if body is None else 201))
        raw = res.read(524289)
        require(len(raw) <= 524288)
        return json.loads(raw), res.getheader("ETag")
    finally:
        con.close()


def connect(cfg, key):
    slug = cfg["repository"]
    require(re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9_.-]+",slug) and ".." not in slug)
    jwt = app_jwt(cfg,key)
    installations = api("/app/installations?per_page=2",jwt)[0]
    require(len(installations)==1)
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

    def call(path, **kw):
        return api("/repos/"+slug+path,token,**kw)

    meta=call("")[0]
    require(meta["id"]==cfg["repo"] and meta["owner"]["id"]==cfg["owner"]
            and meta["private"] is True and meta["full_name"]==slug and meta["has_issues"]
            and not meta["archived"] and not meta["disabled"])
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
        return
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
        if not any(match(c) for c in comments):
            return  # ambiguous post: never repeat it
    else:
        # Pin the current revision immediately before a single external write.
        require(catalog({"kind":"pending"})["next"]==row)
        state.put("attempt:"+tag,"1")
        require(match(call(base+"/comments",body={"body":body})[0]))
    catalog(dict(kind="sent",marker=tag))


class State:
    def __init__(self,path):
        self.db=sqlite3.connect(path)
        self.db.execute("CREATE TABLE IF NOT EXISTS poll(k TEXT PRIMARY KEY,v TEXT NOT NULL)")

    def get(self,k):
        row=self.db.execute("SELECT v FROM poll WHERE k=?",(k,)).fetchone()
        return row[0] if row else None

    def put(self,k,v):
        with self.db:
            self.db.execute("INSERT OR REPLACE INTO poll VALUES(?,?)",(k,str(v)))


def tick(cfg,call,catalog,state):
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
                process(cfg,issue,call,catalog)
                process(cfg,issue,call,catalog,entry)
            else:
                process(cfg,entry,call,catalog)
        # Complete a bounded scan before enabling conditional first-page reads.
        state.put(route,page+1 if len(entries)==5 else 1)
        if page==1:
            state.put("etag:"+url,etag if etag and len(entries)<5 else "")
    if cfg["replies"]:
        deliver(cfg,call,catalog,state)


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
        tick(cfg,call,rpc,state)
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
