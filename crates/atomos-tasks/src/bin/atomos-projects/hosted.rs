//! Hosted project metadata. No Git or network operation belongs in this module.
use super::*;
use rustix::net::sockopt::{set_socket_timeout, socket_peercred, Timeout};
use std::io::Read;

const SCHEMA: &str = "
CREATE TABLE hosted_policy(
 singleton INTEGER PRIMARY KEY CHECK(singleton=1), version INTEGER NOT NULL CHECK(version=1),
 anchor TEXT NOT NULL REFERENCES project(id), owner TEXT NOT NULL, owner_id INTEGER NOT NULL,
 stamp TEXT NOT NULL, deadline INTEGER NOT NULL, only_slug TEXT
) STRICT;
CREATE TABLE hosted_request(
 token TEXT PRIMARY KEY, id TEXT NOT NULL UNIQUE, name TEXT NOT NULL COLLATE NOCASE UNIQUE,
 slug TEXT NOT NULL COLLATE NOCASE UNIQUE, channel TEXT NOT NULL, grant_hash TEXT,
 deadline INTEGER NOT NULL, state TEXT NOT NULL CHECK(state IN ('pending','blocked','unknown','verified')),
 lease TEXT UNIQUE, repository_id INTEGER UNIQUE, tip TEXT, inspected INTEGER NOT NULL DEFAULT 0,
 CHECK((state='verified')=(repository_id IS NOT NULL AND tip IS NOT NULL))
) STRICT;
CREATE TABLE hosted_event(
 token TEXT NOT NULL REFERENCES hosted_request(token), step TEXT NOT NULL,
 at INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;
CREATE TABLE hosted_check(
 project TEXT NOT NULL REFERENCES project(id), source INTEGER NOT NULL, proof TEXT NOT NULL,
 grant_hash TEXT NOT NULL, deadline INTEGER NOT NULL, lease TEXT UNIQUE, started INTEGER, evidence TEXT,
 PRIMARY KEY(project,source)
) STRICT;";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    anchor: String,
    owner_login: String,
    owner_id: i64,
    enabled: bool,
    expires_at: i64,
    discovery_policy: Option<PathBuf>,
    only_slug: Option<String>,
}

fn protected(path: &Path) -> Result<Vec<u8>> {
    let mut f = File::options()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let m = f.metadata()?;
    check(
        path.is_absolute()
            && m.is_file()
            && m.nlink() == 1
            && m.len() <= 16384
            && (m.uid() == 0 || m.uid() == rustix::process::geteuid().as_raw())
            && matches!(m.mode() & 0o7777, 0o400 | 0o440 | 0o600 | 0o640),
    )?;
    let mut b = Vec::new();
    f.read_to_end(&mut b)?;
    check(b.len() == m.len() as usize)?;
    Ok(b)
}

pub(super) fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn now(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT unixepoch()", [], |r| r.get(0))?)
}
fn load(path: &Path) -> Result<(Policy, String)> {
    let b = protected(path)?;
    let p: Policy = serde_json::from_slice(&b)?;
    key(&p.anchor)?;
    check(
        p.owner_id > 0
            && p.owner_login.len() <= 39
            && valid_slug(&p.owner_login.to_ascii_lowercase())
            && p.only_slug.as_deref().map_or(true, valid_slug),
    )?;
    Ok((p, digest(&b)))
}

pub(super) fn enabled(db: &Connection) -> Result<bool> {
    workspace::exists(db, "hosted_policy")
}

fn enroll(db: &mut Connection, path: &Path) -> Result<Value> {
    let (p, stamp) = load(path)?;
    open(db, &p.anchor)?;
    check(work::enabled(db, &p.anchor)? && p.enabled && p.expires_at > now(db)? && !enabled(db)?)?;
    // Preserve rowids, keys, and all child references. SQLite needs a rebuild
    // to allow NULL checkout; never infer remote projects from legacy values.
    check(db.query_row("SELECT count(*) FROM sqlite_schema WHERE tbl_name='project' AND type IN ('index','trigger') AND sql IS NOT NULL",[],|r|r.get::<_,i64>(0))?==0)?;
    db.execute_batch("PRAGMA foreign_keys=OFF")?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE project_next(
 id TEXT PRIMARY KEY, request_key TEXT UNIQUE NOT NULL, intent TEXT NOT NULL,
 name TEXT NOT NULL, revision INTEGER NOT NULL DEFAULT 1,
 checkout TEXT UNIQUE, origin TEXT, stage TEXT, origin_pin TEXT, candidate TEXT, binding TEXT,
 CHECK(checkout IS NOT NULL OR (origin IS NULL AND stage IS NULL AND origin_pin IS NULL AND candidate IS NULL))
 ) STRICT;
 INSERT INTO project_next(rowid,id,request_key,intent,name,revision,checkout,origin,stage,origin_pin,candidate,binding) SELECT rowid,* FROM project;")?;
    tx.execute_batch("DROP TABLE project; ALTER TABLE project_next RENAME TO project;")?;
    tx.execute_batch(SCHEMA)?;
    tx.execute(
        "INSERT INTO hosted_policy VALUES(1,1,?,?,?,?,?,?)",
        params![
            p.anchor,
            p.owner_login,
            p.owner_id,
            stamp,
            p.expires_at,
            p.only_slug
        ],
    )?;
    tx.execute_batch(
        "CREATE TRIGGER hosted_only BEFORE INSERT ON project
 WHEN NEW.checkout IS NOT NULL OR NOT EXISTS(SELECT 1 FROM hosted_request WHERE id=NEW.id
 AND token=NEW.request_key AND state='verified')
 BEGIN SELECT RAISE(ABORT,'hosted only'); END;",
    )?;
    check(
        tx.prepare("PRAGMA foreign_key_check")?
            .query([])?
            .next()?
            .is_none(),
    )?;
    history::commit(tx)?;
    db.execute_batch("PRAGMA foreign_keys=ON")?;
    Ok(json!({"state":"hosted"}))
}

pub(super) fn receipt(db: &Connection, token: &str) -> Result<Option<Value>> {
    if !enabled(db)? {
        return Ok(None);
    }
    Ok(db.query_row("SELECT r.id,r.name,r.slug,r.state,p.owner,p.owner_id,r.repository_id,r.tip
      FROM hosted_request r CROSS JOIN hosted_policy p WHERE token=? AND p.singleton=1 AND p.version=1",[token],
      |r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"slug":r.get::<_,String>(2)?,
       "state":r.get::<_,String>(3)?,"owner":r.get::<_,String>(4)?,"owner_id":r.get::<_,i64>(5)?,
       "repository_id":r.get::<_,Option<i64>>(6)?,"tip":r.get::<_,Option<String>>(7)?}))).optional()?)
}
pub(super) fn identity(db: &Connection, id: &str) -> Result<Option<Value>> {
    if !enabled(db)? {
        return Ok(None);
    }
    let row=db.query_row("SELECT request_key,binding,checkout IS NULL,revision,name,origin IS NULL FROM project WHERE id=?",[id],
        |r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,bool>(2)?,r.get::<_,i64>(3)?,r.get::<_,String>(4)?,r.get::<_,bool>(5)?))).optional()?;
    let Some((token, binding, remote, revision, name, no_origin)) = row else {
        return Ok(None);
    };
    if !remote {
        return Ok(None);
    }
    let mut item = receipt(db, &token)?.ok_or("missing hosted receipt")?;
    check(no_origin && item["state"]=="verified" && item["id"]==id && binding==Some(digest(&serde_json::to_vec(&item)?))
       && db.query_row("SELECT EXISTS(SELECT 1 FROM history WHERE project=? AND position=1 AND kind='project_created')",[id],|r|r.get(0))?)?;
    item["name"] = json!(name);
    item["revision"] = json!(revision);
    item["local_origin"] = json!(false);
    item["hosted"] = json!(true);
    item["default_branch"] = json!("main");
    Ok(Some(item))
}
pub(super) fn request(
    db: &mut Connection,
    anchor: &str,
    token: &str,
    name: &str,
    slug: &str,
    channel: &str,
    grant: Option<(&str, i64)>,
) -> Result<Value> {
    key(token)?;
    label(name)?;
    check(valid_slug(slug))?;
    let (limit, only): (i64, Option<String>) = db.query_row(
        "SELECT deadline,only_slug FROM hosted_policy WHERE anchor=? AND version=1",
        [anchor],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(only.map_or(true, |s| s == slug))?;
    if let Some(r) = receipt(db, token)? {
        check(
            r["name"] == name
                && r["slug"] == slug
                && db.query_row(
                    "SELECT channel=? FROM hosted_request WHERE token=?",
                    params![channel, token],
                    |r| r.get(0),
                )?,
        )?;
        if r["state"] == "verified" {
            let id = r["id"].as_str().ok_or("project")?;
            check(workspace::trash_revision(db, id)? == 0)?;
            workspace::member(db, anchor, id)?;
            open(db, id)?;
        }
        return Ok(r);
    }
    let tx = db.transaction()?;
    check(limit>now(&tx)? && tx.query_row("SELECT count(*)<256 AND (SELECT count(*) FROM project)+count(*) FILTER(WHERE state IN ('pending','unknown'))<32 FROM hosted_request",[],|r|r.get(0))?)?;
    check(!tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM project WHERE request_key=? OR name=? COLLATE NOCASE)",
        params![token, name],
        |r| r.get::<_, bool>(0),
    )?)?;
    let deadline = limit.min(now(&tx)? + 600).min(grant.map_or(limit, |v| v.1));
    check(deadline > now(&tx)?)?;
    tx.execute(
        "INSERT INTO hosted_request(token,id,name,slug,channel,grant_hash,deadline,state)
      VALUES(?,lower(hex(randomblob(16))),?,?,?,?,?,'pending')",
        params![token, name, slug, channel, grant.map(|v| v.0), deadline],
    )?;
    event(&tx, token, "pending")?;
    history::commit(tx)?;
    receipt(db, token)?.ok_or("missing".into())
}
fn event(tx: &Connection, token: &str, state: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO hosted_event(token,step) VALUES(?,?)",
        params![token, state],
    )?;
    Ok(())
}
pub(super) fn index(db: &Connection, anchor: &str) -> Result<Value> {
    let owner: String = db.query_row(
        "SELECT owner FROM hosted_policy WHERE anchor=?",
        [anchor],
        |r| r.get(0),
    )?;
    let mut q=db.prepare("SELECT name,slug,state FROM hosted_request WHERE state!='verified' ORDER BY rowid DESC LIMIT 32")?;
    let items=q.query_map([],|r|Ok(json!({"name":r.get::<_,String>(0)?,"slug":r.get::<_,String>(1)?,"state":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"owner":owner,"requests":items}))
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Next,
    Permit {
        lease: String,
    },
    Finish {
        lease: String,
        state: String,
        repository_id: Option<i64>,
        tip: Option<String>,
    },
    Checked {
        lease: String,
        sha256: Option<String>,
    },
}

fn allowed(db: &Connection, p: &Policy, grant: Option<String>, until: i64) -> Result<bool> {
    let now = now(db)?;
    if !p.enabled || now >= until || now >= p.expires_at {
        return Ok(false);
    }
    if let Some(expected) = grant {
        let Some(path) = &p.discovery_policy else {
            return Ok(false);
        };
        let Ok(raw) = protected(path) else {
            return Ok(false);
        };
        if digest(&raw) != expected {
            return Ok(false);
        }
        let v: Value = serde_json::from_slice(&raw)?;
        return Ok(v["grant"]["anchor"] == p.anchor
            && v["provision"] == p.owner_login
            && v["grant"]["expires_at"].as_i64().is_some_and(|t| t > now));
    }
    Ok(true)
}
fn permitted(db: &Connection, p: &Policy, token: &str) -> Result<bool> {
    let (grant, until) = db.query_row(
        "SELECT grant_hash,deadline FROM hosted_request WHERE token=?",
        [token],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    allowed(db, p, grant, until)
}

fn next(tx: &Connection, p: &Policy) -> Result<Value> {
    // A durable unknown always means GET only, even if the sender died
    // between the claim and the first network instruction.
    let row = tx
        .query_row(
            "SELECT token,state FROM hosted_request WHERE state='pending' OR
      (state='unknown' AND inspected<3 AND deadline>unixepoch() AND
       (SELECT max(at) FROM hosted_event WHERE token=hosted_request.token)<=unixepoch()-60)
      ORDER BY state,rowid LIMIT 1",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    if let Some((token, state)) = row {
        let fresh = state == "pending";
        if !permitted(tx, p, &token)? {
            tx.execute("UPDATE hosted_request SET state=CASE WHEN state='pending' THEN 'blocked' ELSE state END, inspected=3 WHERE token=?",[&token])?;
            event(tx, &token, "permission_denied")?;
            return Ok(json!({"op":"idle"}));
        }
        let lease:String=tx.query_row("UPDATE hosted_request SET state='unknown',lease=lower(hex(randomblob(16))),inspected=inspected+1 WHERE token=? RETURNING lease",[&token],|r|r.get(0))?;
        let item = receipt(tx, &token)?.ok_or("missing")?;
        let kind = if fresh { "create" } else { "reconcile" };
        event(tx, &token, kind)?;
        return Ok(json!({"op":kind,"key":token,"slug":item["slug"],"lease":lease}));
    }
    next_check(tx, p)
}

fn finish(
    tx: &Connection,
    p: &Policy,
    token: &str,
    state: &str,
    repo: Option<i64>,
    tip: Option<String>,
) -> Result<()> {
    check(matches!(state, "verified" | "blocked" | "unknown"))?;
    if !permitted(tx, p, token)? {
        tx.execute(
            "UPDATE hosted_request SET lease=NULL,inspected=3 WHERE token=?",
            [token],
        )?;
        return event(tx, token, "revoked");
    }
    if state == "verified" {
        check(repo.is_some_and(|v| v > 0) && tip.as_ref().is_some_and(|v| hex(v, 40)))?;
    } else {
        check(repo.is_none() && tip.is_none())?
    }
    check(tx.execute("UPDATE hosted_request SET state=?,repository_id=?,tip=?,lease=NULL WHERE token=? AND state='unknown'",params![state,repo,tip,token])?==1)?;
    event(tx, token, state)?;
    if state == "verified" {
        let info = receipt(tx, token)?.ok_or("receipt")?;
        let id = info["id"].as_str().ok_or("id")?;
        let name = info["name"].as_str().ok_or("name")?;
        let pin = digest(&serde_json::to_vec(&info)?);
        check(!Path::new(id).try_exists()?)?;
        tx.execute(
            "INSERT INTO project(id,request_key,intent,name) VALUES(?,?,?,?)",
            params![id, token, pin, name],
        )?;
        workspace::enroll(tx, &p.anchor, id)?;
        publish(tx, id, &pin)?;
        open(tx, id)?;
    }
    Ok(())
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn eligible(db: &Connection, p: &Policy, id: &str, pos: i64) -> Result<bool> {
    let (stamp, deadline, proof) = db.query_row(
        "SELECT grant_hash,deadline,proof FROM hosted_check WHERE project=? AND source=?",
        params![id, pos],
        |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)),
    )?;
    Ok(allowed(db,p,Some(stamp),deadline)? && workspace::trash_revision(db,id)?==0
        && digest(&serde_json::to_vec(&open(db,id)?)?)==proof
        && db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_approval a JOIN project_plan p USING(project,source)
        JOIN mcp_submission m ON m.project=a.project AND m.position=a.source
        WHERE a.project=? AND a.source=? AND a.saved=p.saved AND a.effect='repository' AND a.state='queued' AND a.proof=? AND a.sender=m.sender)",params![id,pos,proof],|r|r.get(0))?)
}

fn next_check(tx: &Connection, p: &Policy) -> Result<Value> {
    if !workspace::exists(tx, "mcp_approval")? {
        return Ok(json!({"op":"idle"}));
    }
    let Some((id,pos,started))=tx.query_row("SELECT c.project,c.source,c.started IS NOT NULL FROM hosted_check c
      JOIN mcp_approval a USING(project,source) WHERE a.state='queued' AND (c.started IS NULL OR c.started<unixepoch()-180)
      ORDER BY c.rowid LIMIT 1",[],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,bool>(2)?))).optional()? else{return Ok(json!({"op":"idle"}))};
    if started || !eligible(tx, p, &id, pos)? {
        tx.execute("UPDATE mcp_approval SET state='failed',finished=unixepoch() WHERE project=? AND source=?",params![id,pos])?;
        return Ok(json!({"op":"idle"}));
    }
    let lease: String = tx.query_row(
        "UPDATE hosted_check SET lease=lower(hex(randomblob(16))),started=unixepoch()
        WHERE project=? AND source=? AND started IS NULL RETURNING lease",
        params![id, pos],
        |r| r.get(0),
    )?;
    let info = open(tx, &id)?;
    Ok(
        json!({"op":"check","lease":lease,"slug":info["slug"],"repository_id":info["repository_id"],"tip":info["tip"]}),
    )
}
fn receive(tx: &Connection, p: &Policy, msg: Operation) -> Result<Value> {
    let ok = json!({"state":"recorded"});
    match msg {
        Operation::Next => next(tx, p),
        Operation::Checked { lease, sha256 } => {
            key(&lease)?;
            let (id, pos) = tx.query_row(
                "SELECT project,source FROM hosted_check WHERE lease=?",
                [&lease],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )?;
            let valid = sha256.as_ref().is_some_and(|v| hex(v, 64)) && eligible(tx, p, &id, pos)?;
            let state = if valid { "checked" } else { "failed" };
            check(tx.execute("UPDATE mcp_approval SET state=?,finished=unixepoch() WHERE project=? AND source=? AND state='queued'",params![state,id,pos])?==1)?;
            tx.execute(
                "UPDATE hosted_check SET evidence=?,lease=NULL WHERE lease=?",
                params![sha256.filter(|_| valid), lease],
            )?;
            Ok(ok)
        }
        Operation::Permit { lease } => {
            key(&lease)?;
            let token:String=tx.query_row("SELECT token FROM hosted_request WHERE state='unknown' AND lease=? AND inspected=1",[&lease],|r|r.get(0))?;
            check(permitted(tx, p, &token)?)?;
            check(!tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM hosted_event WHERE token=? AND step='post')",
                [&token],
                |r| r.get::<_, bool>(0),
            )?)?;
            event(tx, &token, "post")?;
            Ok(ok)
        }
        Operation::Finish {
            lease,
            state,
            repository_id,
            tip,
        } => {
            key(&lease)?;
            let token: String = tx.query_row(
                "SELECT token FROM hosted_request WHERE state='unknown' AND lease=?",
                [&lease],
                |r| r.get(0),
            )?;
            if state == "verified" {
                check(tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM hosted_event WHERE token=? AND step='post')",
                    [&token],
                    |r| r.get(0),
                )?)?;
            }
            finish(tx, p, &token, &state, repository_id, tip)?;
            Ok(ok)
        }
    }
}

pub(super) fn run(args: &[String]) -> Result<Value> {
    if let [flag, path] = args {
        check(flag == "--enable-hosted")?;
        let (_lock, _, mut db, ready) = acquire(false, false, true)?;
        check(ready)?;
        return enroll(&mut db, Path::new(path));
    }
    let [flag, config, peer] = args else {
        return Err("usage".into());
    };
    check(flag == "--hosted-broker")?;
    let uid = peer.parse::<u32>()?;
    let cred = socket_peercred(io::stdin())?;
    check(uid != 0 && uid == cred.uid.as_raw() && cred.pid.as_raw_nonzero().get() > 0)?;
    set_socket_timeout(
        io::stdin(),
        Timeout::Recv,
        Some(std::time::Duration::from_secs(3)),
    )?;
    let mut raw = Vec::new();
    io::stdin().take(4097).read_to_end(&mut raw)?;
    check(raw.len() <= 4096)?;
    let (p, stamp) = load(Path::new(config))?;
    let (_lock, _, mut db, ready) = acquire(false, false, true)?;
    check(ready && work::enabled(&db, &p.anchor)?)?;
    check(db.query_row("SELECT EXISTS(SELECT 1 FROM hosted_policy WHERE version=1 AND stamp=? AND owner_id=? AND owner=? AND anchor=?)",params![stamp,p.owner_id,p.owner_login,p.anchor],|r|r.get(0))?)?;
    let tx = db.transaction()?;
    let mut reply = receive(&tx, &p, serde_json::from_slice(&raw)?)?;
    check(load(Path::new(config))?.1 == stamp)?;
    reply["policy"] = json!(stamp);
    if tx.changes() > 0 {
        history::commit(tx)?;
    }
    Ok(reply)
}

pub(super) fn slug(name: &str) -> Result<String> {
    check(name.is_ascii())?;
    let value = name.to_ascii_lowercase().replace(' ', "-");
    check(valid_slug(&value))?;
    Ok(value)
}

pub(super) fn confirm(
    db: &Connection,
    anchor: &str,
    name: &str,
    target: Option<&str>,
) -> Result<()> {
    let owner: String = db.query_row(
        "SELECT owner FROM hosted_policy WHERE anchor=?",
        [anchor],
        |r| r.get(0),
    )?;
    check(target == Some(format!("{owner}/{}", slug(name)?).as_str()))
}
