//! Only the isolated inbox adapter may import. Owner actions are separate,
//! revision-bound web operations and cannot run jobs or contact a provider.
use super::*;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS inbox_source(
 slot INTEGER PRIMARY KEY CHECK(slot=1), anchor TEXT NOT NULL REFERENCES project(id),
 repo INTEGER NOT NULL, repository TEXT NOT NULL COLLATE NOCASE, alias TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS inbox_draft(
 receipt TEXT PRIMARY KEY, issue INTEGER NOT NULL, number INTEGER NOT NULL, actor INTEGER NOT NULL,
 revision TEXT NOT NULL, comment INTEGER NOT NULL, target TEXT, name TEXT, generation INTEGER,
 body TEXT NOT NULL, state TEXT NOT NULL, created INTEGER NOT NULL, question TEXT,
 UNIQUE(issue,comment,revision)) STRICT;
CREATE TABLE IF NOT EXISTS inbox_out(
 marker TEXT PRIMARY KEY, issue INTEGER NOT NULL, number INTEGER NOT NULL, status TEXT NOT NULL,
 receipt TEXT NOT NULL, question TEXT, sent INTEGER NOT NULL DEFAULT 0) STRICT;";

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Check {},
    ListProjects {
        anchor: String,
        repo: i64,
        repository: String,
    },
    Add {
        issue: i64,
        number: i64,
        actor: i64,
        revision: String,
        name: Option<String>,
        project: Option<String>,
        body: String,
    },
    Reply {
        issue: i64,
        number: i64,
        actor: i64,
        comment: i64,
        revision: String,
        question: String,
        body: String,
    },
    Question {
        issue: i64,
    },
    Pending {},
    Completion {
        marker: String,
        issue: i64,
        number: i64,
    },
    Sent {
        marker: String,
    },
}
fn send(db: &Connection, receipt: &str, status: &str) -> Result<()> {
    db.execute(
        "UPDATE inbox_out SET sent=1 WHERE receipt=? AND sent=0",
        [receipt],
    )?;
    let marker = digest(format!("issue-receipt-v1:{receipt}:{status}").as_bytes());
    check(db.execute("INSERT INTO inbox_out SELECT ?1,issue,number,?2,receipt,question,0 FROM inbox_draft WHERE receipt=?3",params![marker,status,receipt])?==1)
}

// All task destinations, including the anchor, must still have a verified
// checkout. A GitHub publication binding is neither required nor disclosed.
fn destination(db: &Connection, anchor: &str, id: &str) -> Result<()> {
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    Ok(())
}

// The catalog has a hard cap of 32. Keep the full read under one lock and
// refuse overflow instead of silently returning a partial picker.
fn projects(db: &Connection, anchor: &str) -> Result<Value> {
    let sql = if workspace::exists(db, "workspace_member")? {
        "SELECT id,name FROM project WHERE binding IS NOT NULL AND
         (id=?1 OR id IN (SELECT project FROM workspace_member WHERE anchor=?1))
         ORDER BY id LIMIT 33"
    } else {
        "SELECT id,name FROM project WHERE binding IS NOT NULL AND id=?1"
    };
    let mut stmt = db.prepare(sql)?;
    let mut rows = stmt.query([anchor])?;
    let mut items = Vec::new();
    let mut count = 0;
    while let Some(row) = rows.next()? {
        count += 1;
        check(count <= 32)?;
        let (id, name): (String, String) = (row.get(0)?, row.get(1)?);
        if workspace::trash_revision(db, &id)? % 2 != 0 {
            continue;
        }
        destination(db, anchor, &id)?;
        label(&name)?;
        items.push(json!({"id":id,"name":name}));
    }
    let mut pages: Vec<_> = items.chunks(8).collect();
    if pages.is_empty() {
        pages.push(&[]);
    }
    Ok(json!({"total":items.len(),"pages":pages}))
}

// A saved request alone cannot establish that an application was delivered.
// Only the exact source and accepted build can qualify, including any release.
fn accepted_build(db: &Connection, id: &str, source: i64) -> Result<bool> {
    use work::implementation::commit::{collection, records::preview};
    if !workspace::exists(db, "preview_review")? {
        return Ok(false);
    }
    if let Some((oid, _, pos)) = collection::saved(db, id)? {
        return Ok(
            pos == source && preview::verdict(db, id, &oid)?.is_some_and(|r| r.0 == "accepted")
        );
    }
    if !workspace::exists(db, "preview_check")? {
        return Ok(false);
    }
    let task: Option<String> = db
        .query_row(
            "SELECT c.task FROM preview_check c
         JOIN commit_job j USING(project,task)
         JOIN preview_review r ON r.project=c.project AND r.oid=c.oid
         WHERE c.project=?1 AND c.source=?2 AND c.ordinal=1 AND r.decision='accepted'
         AND j.change_key='records:'||c.source AND j.state='committed'
         AND NOT EXISTS(SELECT 1 FROM planned_task t LEFT JOIN preview_check x
          ON x.project=t.project AND x.source=t.source AND x.ordinal=t.ordinal
          AND x.task=c.task AND x.oid=c.oid AND x.passed>0
          WHERE t.project=c.project AND t.source=c.source AND x.task IS NULL)",
            params![id, source],
            |r| r.get(0),
        )
        .optional()?;
    let Some(task) = task else { return Ok(false) };
    if !workspace::exists(db, "preview_release")? {
        return Ok(true);
    }
    if workspace::exists(db,"github_merge")? && db.query_row(
        "SELECT EXISTS(SELECT 1 FROM preview_release r JOIN github_delivery d USING(project,task)
         JOIN github_merge m USING(task) WHERE r.project=? AND r.task=? AND r.oid=m.oid AND m.tip IS NOT NULL AND d.state='merged')",
         params![id,task],|r|r.get::<_,bool>(0))? {return Ok(true);}
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM preview_release r LEFT JOIN github_delivery d USING(project,task)
         WHERE r.project=? AND r.task=? AND d.state IS NOT 'published')",
        params![id,task],|r|r.get(0))?)
}

fn completion(
    db: &Connection,
    root: &std::path::Path,
    anchor: &str,
    marker: &str,
    issue: i64,
    number: i64,
) -> Result<Value> {
    let (actor, revision, receipt, status, target, generation): (
        i64,
        String,
        String,
        String,
        Option<String>,
        Option<i64>,
    ) = db.query_row(
        "SELECT d.actor,b.revision,d.receipt,d.state,d.target,d.generation
         FROM inbox_out o JOIN inbox_draft d USING(receipt,issue,number)
         JOIN inbox_draft b ON b.issue=d.issue AND b.actor=d.actor AND b.comment=0
         WHERE o.marker=? AND o.issue=? AND o.number=? AND o.sent=1 AND o.status=d.state
         AND d.state IN ('accepted','dismissed') ORDER BY b.rowid DESC LIMIT 1",
        params![marker, issue, number],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        },
    )?;
    let reason = if status == "dismissed" {
        "not_planned"
    } else {
        let project = target.ok_or("missing destination")?;
        if workspace::trash_revision(db, &project)? != generation.unwrap_or(0)
            || destination(db, anchor, &project).is_err()
        {
            return Ok(json!({"state":"held"}));
        }
        let pos:Option<i64>=db.query_row(
          "SELECT e.position FROM message_event e JOIN inbox_draft d ON e.token=substr(d.receipt,33)
           WHERE d.receipt=? AND e.project=d.target AND e.target=e.position AND e.revision=1
           AND e.body=('Inbox #'||d.number||char(10)||d.body)
           AND NOT EXISTS(SELECT 1 FROM message_event v WHERE v.project=e.project AND v.target=e.target AND v.revision>1)",
           [&receipt],|r|r.get(0)).optional()?;
        let Some(pos) = pos else {
            return Ok(json!({"state":"held"}));
        };
        if !accepted_build(db, &project, pos)?
            && !work::implementation::commit::guide_delivery::complete(
                db, root, anchor, &project, pos,
            )
            .unwrap_or(false)
        {
            return Ok(json!({"state":"waiting"}));
        }
        "completed"
    };
    let mut q=db.prepare("SELECT comment,revision FROM inbox_draft WHERE issue=?1 AND comment>0
        AND rowid>(SELECT max(rowid) FROM inbox_draft WHERE issue=?1 AND comment=0) ORDER BY rowid LIMIT 31")?;
    let answers = q
        .query_map([issue], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if answers.len() > 30 {
        return Ok(json!({"state":"held"}));
    }
    Ok(json!({"state":reason,"actor":actor,"revision":revision,"answers":answers}))
}

pub(super) fn control(
    anchor: &str,
    repo: i64,
    repository: &str,
    alias: &str,
    discovery: bool,
    selection: Option<&str>,
) -> Result<Value> {
    let permitted = |db: &Connection, path: &str| -> Result<Vec<Value>> {
        let policy = DiscoverySelection::load(path)?;
        check(policy.anchor == anchor)?;
        let rows = selected_projects(db, anchor, policy.fixed()?)?;
        policy.current()?;
        Ok(rows)
    };
    label(alias)?;
    let op: Action = serde_json::from_slice(&input::read_frame(16384)?)?;
    let (_lock, root, mut db, ready) = acquire(false, false, true)?;
    check(
        ready
            && work::enabled(&db, anchor)?
            && repo > 0
            && repository.len() <= 140
            && repository.matches('/').count() == 1,
    )?;
    open(&db, anchor)?;
    space(&root)?;
    for t in ["github_binding", "github_offer"] {
        if workspace::exists(&db, t)? {
            check(!db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {t} WHERE repository=? COLLATE NOCASE)"),
                [repository],
                |r| r.get::<_, bool>(0),
            )?)?;
        }
    }
    let tx = db.transaction()?;
    if !workspace::exists(&tx, "inbox_source")? {
        check(matches!(op, Action::Check {}))?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO inbox_source VALUES(1,?,?,?,?)",
            params![anchor, repo, repository, alias],
        )?;
        history::commit(tx)?;
        return Ok(json!({"active":true}));
    }
    check(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM inbox_source WHERE anchor=? AND repo=? AND repository=? AND alias=?)",
        params![anchor, repo, repository,alias],
        |r| r.get(0),
    )?)?;
    let (issue, number, actor, revision, comment, target, name, body) = match op {
        Action::Check {} => return Ok(json!({"active":true})),
        Action::ListProjects {
            anchor: expected,
            repo: number,
            repository: slug,
        } => {
            check(discovery && expected == anchor && number == repo && slug == repository)?;
            if let Some(scope) = selection {
                let mut items = permitted(&tx, scope)?;
                items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
                return Ok(json!({"total":items.len(),"pages":[items]}));
            }
            return projects(&tx, anchor);
        }
        Action::Question { issue } => {
            let q=tx.query_row("SELECT revision,question FROM inbox_draft WHERE issue=? AND state='question'",[issue],
                |r|Ok(json!({"revision":r.get::<_,String>(0)?,"reference":r.get::<_,String>(1)?}))).optional()?;
            return Ok(json!({"question":q}));
        }
        Action::Completion {
            marker,
            issue,
            number,
        } => return completion(&tx, &root, anchor, &marker, issue, number),
        Action::Pending {} => {
            let next=tx.query_row("SELECT marker,number,issue,status,receipt,question FROM inbox_out WHERE sent=0 ORDER BY rowid LIMIT 1",[],
            |r| Ok(json!({"marker":r.get::<_,String>(0)?,"number":r.get::<_,i64>(1)?,"issue":r.get::<_,i64>(2)?,"status":r.get::<_,String>(3)?,"receipt":r.get::<_,String>(4)?,"question":r.get::<_,Option<String>>(5)?}))).optional()?;
            return Ok(json!({"next":next}));
        }
        Action::Sent { marker } => {
            check(
                tx.execute(
                    "UPDATE inbox_out SET sent=1 WHERE marker=? AND sent=0",
                    [marker],
                )? == 1,
            )?;
            history::commit(tx)?;
            return Ok(json!({"sent":true}));
        }
        Action::Add {
            issue,
            number,
            actor,
            revision,
            name,
            project,
            body,
        } => {
            check(name.is_some() != project.is_some())?;
            if let Some(n) = &name {
                label(n)?;
            }
            (issue, number, actor, revision, 0, project, name, body)
        }
        Action::Reply {
            issue,
            number,
            actor,
            comment,
            revision,
            question,
            body,
        } => {
            check(comment > 0 && body.len() <= 240 && !body.trim().is_empty())?;
            let (project,name,text):(Option<String>,Option<String>,String)=tx.query_row(
             "SELECT target,name,body FROM inbox_draft WHERE issue=? AND number=? AND question=? AND actor=? AND state='question'",
             params![issue,number,question,actor],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
            (
                issue,
                number,
                actor,
                revision,
                comment,
                project,
                name,
                format!("{text}\nClarification: {body}"),
            )
        }
    };
    check(
        issue > 0
            && number > 0
            && actor > 0
            && revision.len() == 64
            && revision.bytes().all(|x| x.is_ascii_hexdigit())
            && body.len() <= 8192 - 64
            && !body.trim().is_empty()
            && body.chars().all(|c| !c.is_control() || c == '\n'),
    )?;
    let receipt = digest(&serde_json::to_vec(&(repo, issue, comment, &revision))?);
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM inbox_draft WHERE receipt=? OR (issue=? AND state IN ('accepting','accepted','dismissed')) OR (?!=0 AND comment=?))",
        params![receipt,issue,comment,comment],|r|r.get::<_,bool>(0))?{return Ok(json!({"state":"seen"}))}
    let generation = if let Some(id) = &target {
        if let Some(scope) = selection {
            if !permitted(&tx, scope)?.iter().any(|item| item["id"] == *id) {
                return Ok(json!({"state":"refused"}));
            }
        }
        if destination(&tx, anchor, id).is_err() {
            return Ok(json!({"state":"refused"}));
        }
        Some(workspace::trash_revision(&tx, id)?)
    } else {
        None
    };
    check(tx.query_row("SELECT count(*)<2048 FROM inbox_draft", [], |r| r.get(0))?)?;
    tx.execute(
        "UPDATE inbox_out SET sent=1 WHERE issue=? AND sent=0",
        [issue],
    )?;
    tx.execute("UPDATE inbox_draft SET state='superseded' WHERE issue=? AND state IN ('pending','question')",[issue])?;
    tx.execute(
        "INSERT INTO inbox_draft VALUES(?,?,?,?,?,?,?,?,?,?,'pending',unixepoch(),NULL)",
        params![receipt, issue, number, actor, revision, comment, target, name, generation, body],
    )?;
    send(&tx, &receipt, "received")?;
    history::commit(tx)?;
    Ok(json!({"state":"received"}))
}

pub(super) fn list(db: &Connection, anchor: &str) -> Result<Option<Value>> {
    if !workspace::exists(db, "inbox_source")? {
        return Ok(None);
    }
    let (repository, alias): (String, String) = db.query_row(
        "SELECT repository,alias FROM inbox_source WHERE anchor=?",
        [anchor],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut q=db.prepare("SELECT receipt,number,actor,target,name,body,state,created FROM inbox_draft WHERE state IN ('pending','question','accepting') ORDER BY state='question',rowid LIMIT 4")?;
    let rows=q.query_map([],|r|Ok(json!({"receipt":r.get::<_,String>(0)?,"number":r.get::<_,i64>(1)?,
        "actor":r.get::<_,i64>(2)?,"project":r.get::<_,Option<String>>(3)?,"name":r.get::<_,Option<String>>(4)?,
        "body":r.get::<_,String>(5)?,"state":r.get::<_,String>(6)?,"created_s":r.get::<_,i64>(7)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(
        json!({"repository":repository,"alias":alias,"items":rows}),
    ))
}

// A name in the message body is never evidence of who sent it.
pub(super) fn annotate(db: &Connection, anchor: &str, id: &str, page: &mut Value) -> Result<()> {
    if workspace::exists(db, "mcp_submission")? {
        let mut query =
            String::from("SELECT sender FROM mcp_submission WHERE project=?1 AND position=?2");
        if workspace::exists(db, "mcp_decision")? {
            query.push_str(
                " UNION ALL SELECT sender FROM mcp_decision WHERE project=?1 AND reply=?2",
            );
        }
        let mut q = db.prepare(&query)?;
        if let Some(events) = page["events"].as_array_mut() {
            for event in events {
                if event["kind"] == "message"
                    && event["revision"] == 1
                    && event["forgotten"] != true
                {
                    if let Some((_, pos)) = event["cursor"].as_str().and_then(|x| x.split_once(':'))
                    {
                        if let Some(alias) = q
                            .query_row(params![id, pos.parse::<i64>()?], |r| r.get::<_, String>(0))
                            .optional()?
                        {
                            event["inbox_sender"] = json!(alias);
                        }
                    }
                }
            }
        }
    }
    if !workspace::exists(db, "inbox_source")? {
        return Ok(());
    }
    let mut q = db.prepare(
        "SELECT s.alias FROM inbox_source s JOIN inbox_draft d
        ON s.anchor=?1 JOIN message_event e ON e.project=d.target AND e.token=substr(d.receipt,33)
        WHERE d.state='accepted' AND d.target=?2 AND e.position=?3 AND e.revision=1",
    )?;
    if let Some(events) = page["events"].as_array_mut() {
        for event in events {
            if event["kind"] != "message" || event["revision"] != 1 || event["forgotten"] == true {
                continue;
            }
            let Some((_, pos)) = event["cursor"].as_str().and_then(|x| x.split_once(':')) else {
                continue;
            };
            let source: Option<String> = q
                .query_row(params![anchor, id, pos.parse::<i64>()?], |r| r.get(0))
                .optional()?;
            if let Some(alias) = source {
                event["inbox_sender"] = json!(alias);
            }
        }
    }
    Ok(())
}

pub(super) fn review(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    receipt: String,
    decision: String,
    repository: Option<String>,
) -> Result<Value> {
    check(work::enabled(db, anchor)?)?;
    let (project,name,generation,text,state,num):(Option<String>,Option<String>,Option<i64>,String,String,i64)=db.query_row(
        "SELECT target,name,generation,body,state,number FROM inbox_draft WHERE receipt=? AND EXISTS(SELECT 1 FROM inbox_source WHERE anchor=?)",
        params![receipt,anchor],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    check(state == "pending" || state == "question" || state == "accepting")?;
    space(root)?;
    if decision == "dismiss" || decision == "ask" {
        check(state == "pending" || (decision == "dismiss" && state == "question"))?;
        let status = if decision == "ask" {
            "question"
        } else {
            "dismissed"
        };
        let tx = db.transaction()?;
        tx.execute("UPDATE inbox_draft SET state=?,question=CASE WHEN ?='question' THEN lower(hex(randomblob(16))) END WHERE receipt=?",params![status,status,receipt])?;
        send(&tx, &receipt, status)?;
        history::commit(tx)?;
        return Ok(json!({"live":false,"state":status}));
    }
    check(decision == "accept" && state != "question")?;
    if project.is_none() && crate::hosted::enabled(db)? {
        crate::hosted::confirm(
            db,
            anchor,
            name.as_deref().ok_or("name")?,
            repository.as_deref(),
        )?;
    } else {
        check(repository.is_none())?;
    }
    if let Some(id) = &project {
        destination(db, anchor, id)?;
        check(
            generation == Some(workspace::trash_revision(db, id)?)
                && dialog::describe(db, id)?["phase"] == "closed",
        )?;
    } else if state == "pending" {
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM project WHERE name=? COLLATE NOCASE)",
            [&name],
            |r| r.get::<_, bool>(0),
        )?)?;
    }
    // Pin before creating anything. After interruption only the same request
    // can resume, using the ordinary idempotency keys for create and post.
    if state == "pending" {
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE inbox_draft SET state='accepting' WHERE receipt=?",
            [&receipt],
        )?;
        history::commit(tx)?;
    }
    let id = match project {
        Some(id) => id,
        None if crate::hosted::enabled(db)? => {
            let name = name.ok_or("name")?;
            let r = crate::hosted::request(
                db,
                anchor,
                &receipt[..32],
                &name,
                &crate::hosted::slug(&name)?,
                "inbox",
                None,
            )?;
            if r["state"] != "verified" {
                return Ok(json!({"live":false,"state":r["state"]}));
            }
            r["id"].as_str().ok_or("id")?.to_owned()
        }
        None => create(
            db,
            root,
            &Request::Create {
                key: receipt[..32].into(),
                name: name.ok_or("name")?,
            },
            Some(anchor),
        )?["id"]
            .as_str()
            .ok_or("id")?
            .to_string(),
    };
    work::apply(
        db,
        root,
        anchor,
        &id,
        work::Action::Note {
            key: receipt[32..].into(),
            text: format!("Inbox #{num}\n{text}"),
        },
    )?;
    let tx = db.transaction()?;
    check(tx.execute("UPDATE inbox_draft SET state='accepted',target=? WHERE receipt=? AND state='accepting'",params![id,receipt])?==1)?;
    send(&tx, &receipt, "accepted")?;
    history::commit(tx)?;
    Ok(json!({"live":false,"project":id,"state":"accepted"}))
}

#[test]
fn completion_requires_every_check_and_requested_delivery() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch(
        "CREATE TABLE preview_check(project,source,task,ordinal,oid,passed);
         CREATE TABLE commit_job(project,task,change_key,state);
         CREATE TABLE planned_task(project,source,ordinal);
         CREATE TABLE preview_review(project,oid,decision);
         INSERT INTO planned_task VALUES('p',8,1),('p',8,2);
         INSERT INTO commit_job VALUES('p','task','records:8','committed');
         INSERT INTO preview_review VALUES('p','oid','accepted');
         INSERT INTO preview_check VALUES('p',8,'task',1,'oid',3);",
    )?;
    assert!(!accepted_build(&db, "p", 8)?);
    db.execute(
        "INSERT INTO preview_check VALUES('p',8,'task',2,'oid',1)",
        [],
    )?;
    assert!(accepted_build(&db, "p", 8)?);
    assert!(!accepted_build(&db, "p", 9)?);
    assert!(!accepted_build(&db, "other", 8)?);
    db.execute_batch(
        "CREATE TABLE preview_release(project,task);
         CREATE TABLE github_delivery(project,task,state);
         INSERT INTO preview_release VALUES('p','task');",
    )?;
    assert!(!accepted_build(&db, "p", 8)?);
    db.execute(
        "INSERT INTO github_delivery VALUES('p','task','queued')",
        [],
    )?;
    assert!(!accepted_build(&db, "p", 8)?);
    db.execute("UPDATE github_delivery SET state='published'", [])?;
    assert!(accepted_build(&db, "p", 8)?);
    db.execute("UPDATE preview_review SET decision='changes'", [])?;
    assert!(!accepted_build(&db, "p", 8)?);
    Ok(())
}
