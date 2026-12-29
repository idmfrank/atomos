//! Explicit browser scope. Only the qualified project and its newly
//! provisioned children are visible. The owner RPC is never a web operation.
use super::{
    acquire, check, create, dialog, history, input, key, open, replay, Request, Result, LIMIT,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{env, path::Path};

pub(super) fn exists(db: &Connection, table: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
        [table],
        |r| r.get(0),
    )?)
}

pub(super) fn enroll(db: &Connection, anchor: &str, id: &str) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS workspace_member(
        project TEXT PRIMARY KEY REFERENCES project(id),anchor TEXT NOT NULL REFERENCES project(id)) STRICT;")?;
    db.execute(
        "INSERT INTO workspace_member VALUES(?,?)",
        params![id, anchor],
    )?;
    // Reject ambiguous labels even for simultaneous creates or a lost reply
    // followed by a fresh creation key. Do not test unrelated project names.
    check(db.query_row(
        "SELECT NOT EXISTS(
      SELECT 1 FROM project other JOIN project new ON new.id=?1
      WHERE other.id<>new.id AND other.name=new.name COLLATE NOCASE AND
       (other.id=?2 OR other.id IN (SELECT project FROM workspace_member WHERE anchor=?2)))",
        params![id, anchor],
        |r| r.get(0),
    )?)?;
    history::rotate(db)
}

pub(super) fn member(db: &Connection, anchor: &str, id: &str) -> Result<()> {
    registered(db, anchor, id)?;
    check(trash_revision(db, id)? % 2 == 0)
}

pub(super) fn registered(db: &Connection, anchor: &str, id: &str) -> Result<()> {
    key(id)?;
    check(
        id == anchor
            || db.query_row(
                "SELECT EXISTS(SELECT 1 FROM workspace_member WHERE anchor=? AND project=?)",
                params![anchor, id],
                |r| r.get(0),
            )?,
    )
}

// Odd revisions are in Trash. Restore advances the revision too so a
// delayed request from an old tab cannot delete the restored project.
pub(super) fn trash_revision(db: &Connection, id: &str) -> Result<i64> {
    if !exists(db, "workspace_trash")? {
        return Ok(0);
    }
    Ok(db.query_row(
        "SELECT coalesce((SELECT revision FROM workspace_trash WHERE project=?),0)",
        [id],
        |r| r.get(0),
    )?)
}

#[cfg(feature = "workspace-work")]
fn move_project(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    name: &str,
    expected: i64,
    restore: bool,
) -> Result<Value> {
    check(super::work::enabled(db, anchor)?)?;
    // Move only the visible project. The original identity still scopes the
    // workspace, account and child memberships. Keep one project selectable.
    if !restore {
        let mut other = id != anchor && trash_revision(db, anchor)? % 2 == 0;
        if !other && exists(db, "workspace_member")? {
            let mut q=db.prepare("SELECT w.project FROM workspace_member w JOIN project p ON p.id=w.project WHERE w.anchor=? AND w.project!=? AND p.binding IS NOT NULL")?;
            for row in q.query_map(params![anchor, id], |r| r.get::<_, String>(0))? {
                if trash_revision(db, &row?)? % 2 == 0 {
                    other = true;
                    break;
                }
            }
        }
        check(other)?;
    }
    for table in ["planner_claim", "utility_claim"] {
        if exists(db, table)? {
            check(!db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project=? AND state IN ('sending','checking'))"),[id],|r|r.get::<_,bool>(0))?)?;
        }
    }
    registered(db, anchor, id)?;
    check(open(db, id)?["name"] == name)?;
    let revision = trash_revision(db, id)?;
    check(revision == expected && (revision % 2 == 1) == restore)?;
    if exists(db, "github_delivery")? {
        check(!db.query_row("SELECT EXISTS(SELECT 1 FROM github_delivery WHERE project=? AND state IN ('sending','queued','merge_queued','merging','checking_default'))",[id],|r|r.get::<_,bool>(0))?)?;
    }
    check(dialog::describe(db, id)?["phase"] == "closed")?;
    if exists(db, "commit_job")? {
        check(!db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND state IN ('sending','rehearsing','interrupted','checking','collection_pending','revision_pending'))",[id],|r|r.get::<_,bool>(0))?)?;
    }
    check(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM assignment WHERE project=? AND
        state IN ('awaiting_proposal','queued','running','approved','waiting_approval','interrupted'))",
        [id],
        |r| r.get(0),
    )?)?;
    check(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM change_record WHERE project=? AND phase='pending')",
        [id],
        |r| r.get(0),
    )?)?;
    super::space(root)?;
    let next = revision.checked_add(1).ok_or("revision")?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS workspace_trash(
        project TEXT PRIMARY KEY REFERENCES project(id), revision INTEGER NOT NULL CHECK(revision>0)) STRICT;")?;
    tx.execute("INSERT INTO workspace_trash VALUES(?,?) ON CONFLICT(project) DO UPDATE SET revision=excluded.revision",params![id,next])?;
    history::commit(tx)?;
    Ok(json!({"live":false,"project":id,"revision":next,"deleted":!restore}))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Web {
    #[cfg(feature = "workspace-work")]
    ReviewIssue {
        receipt: String,
        decision: String,
        repository: Option<String>,
    },
    #[cfg(feature = "workspace-work")]
    DeleteProject {
        project: String,
        name: String,
        expected: i64,
    },
    #[cfg(feature = "workspace-work")]
    RestoreProject {
        project: String,
        name: String,
        expected: i64,
    },
    #[cfg(feature = "workspace-work")]
    Work {
        project: String,
        action: super::work::Action,
    },
    Projects {},
    Create {
        key: String,
        name: String,
        #[cfg(feature = "workspace-work")]
        repository: Option<String>,
    },
    Conversation {
        project: String,
        action: replay::Chat,
    },
}

fn web(db: &mut Connection, root: &Path, anchor: &str, action: Web) -> Result<Value> {
    match action {
        #[cfg(feature = "workspace-work")]
        Web::ReviewIssue {
            receipt,
            decision,
            repository,
        } => crate::inbox::review(db, root, anchor, receipt, decision, repository),
        #[cfg(feature = "workspace-work")]
        Web::DeleteProject {
            project,
            name,
            expected,
        } => move_project(db, root, anchor, &project, &name, expected, false),
        #[cfg(feature = "workspace-work")]
        Web::RestoreProject {
            project,
            name,
            expected,
        } => move_project(db, root, anchor, &project, &name, expected, true),
        #[cfg(feature = "workspace-work")]
        Web::Work { project, action } => {
            member(db, anchor, &project)?;
            check(super::work::enabled(db, anchor)?)?;
            let result = super::work::apply(db, root, anchor, &project, action)?;
            Ok(json!({"live":false,"project":project,"result":result}))
        }
        Web::Projects {} => {
            let mut ids = vec![anchor.to_owned()];
            if exists(db, "workspace_member")? {
                let mut q = db.prepare(
                    "SELECT p.id FROM project p JOIN workspace_member w ON w.project=p.id
                  WHERE w.anchor=? AND p.binding IS NOT NULL ORDER BY p.rowid LIMIT 32",
                )?;
                ids.extend(
                    q.query_map([anchor], |r| r.get::<_, String>(0))?
                        .collect::<rusqlite::Result<Vec<_>>>()?,
                );
            }
            let mut projects = vec![];
            let mut trash = Vec::new();
            #[cfg(feature = "workspace-work")]
            let changes = super::work::enabled(db, anchor)?;
            #[cfg(not(feature = "workspace-work"))]
            let changes = false;
            for id in ids {
                // A broken checkout cannot silently become another project.
                let name: String =
                    db.query_row("SELECT name FROM project WHERE id=?", [&id], |r| r.get(0))?;
                let phase = dialog::describe(db, &id)?["phase"].clone();
                let revision = trash_revision(db, &id)?;
                let mut item = json!({"id":id,"name":name,"phase":phase});
                if changes {
                    let created: Option<i64> = db.query_row(
                        "SELECT recorded_s FROM history WHERE project=? AND position=1",
                        [&id],
                        |r| r.get(0),
                    )?;
                    item["created_s"] = json!(created);
                    item["revision"] = json!(revision);
                    #[cfg(feature = "workspace-work")]
                    if let Some(info) = crate::hosted::identity(db, &id)? {
                        item["repository"] = json!(format!(
                            "{}/{}",
                            info["owner"].as_str().ok_or("owner")?,
                            info["slug"].as_str().ok_or("slug")?
                        ));
                    }
                }
                if revision % 2 == 0 {
                    projects.push(item);
                } else if changes {
                    trash.push(item);
                }
            }
            if changes && projects.len() == 1 {
                projects[0]["last_project"] = json!(true);
            }
            let mut result = json!({"live":false,"projects":projects});
            if changes {
                result["trash"] = json!(trash);
                #[cfg(feature = "workspace-work")]
                if crate::hosted::enabled(db)? {
                    result["hosting"] = crate::hosted::index(db, anchor)?;
                }
                #[cfg(feature = "workspace-work")]
                if let Some(data) = crate::inbox::list(db, anchor)? {
                    result["inbox"] = data;
                }
            }
            Ok(result)
        }
        Web::Create {
            key,
            name,
            #[cfg(feature = "workspace-work")]
            repository,
        } => {
            #[cfg(feature = "workspace-work")]
            if crate::hosted::enabled(db)? {
                crate::hosted::confirm(db, anchor, &name, repository.as_deref())?;
                let r = crate::hosted::request(
                    db,
                    anchor,
                    &key,
                    &name,
                    &crate::hosted::slug(&name)?,
                    "workspace",
                    None,
                )?;
                return Ok(
                    json!({"live":false,"state":r["state"],"id":if r["state"]=="verified"{r["id"].clone()}else{Value::Null}}),
                );
            }
            #[cfg(feature = "workspace-work")]
            check(repository.is_none())?;
            let created = create(db, root, &Request::Create { key, name }, Some(anchor))?;
            Ok(json!({"live":false,"id":created["id"]}))
        }
        Web::Conversation { project, action } => {
            member(db, anchor, &project)?;
            let verified = open(db, &project)?;
            match action {
                replay::Chat::Page { before } => {
                    let read = history::Action::Page {
                        before: before.clone(),
                        after: None,
                        query: None,
                    };
                    #[cfg(feature = "workspace-work")]
                    let enabled = super::work::enabled(db, anchor)?;
                    #[cfg(feature = "workspace-work")]
                    let mut page = if enabled {
                        super::work::thread(db, &project, read)?
                    } else {
                        history::apply(db, root, &project, read)?
                    };
                    #[cfg(not(feature = "workspace-work"))]
                    let mut page = history::apply(db, root, &project, read)?;
                    #[cfg(feature = "workspace-work")]
                    if enabled {
                        #[cfg(feature = "conversation-build")]
                        if before.is_none() && verified["hosted"] != true {
                            super::work::implementation::commit::program::conversation::utility::annotate(db,root,anchor,&project,&mut page)?;
                        }
                        crate::inbox::annotate(db, anchor, &project, &mut page)?;
                        page["work_enabled"] = json!(true);
                        page["hosted"] = json!(verified["hosted"] == true);
                        if verified["hosted"] != true && exists(&db, "commit_job")? {
                            page["commit_enabled"] = json!(true);
                            page["commit_pending"]=json!(db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND state IN ('queued','candidate','publishing','claimed','sending','rehearsing','collection_pending','revision_pending','checking'))",[&project],|r|r.get::<_,bool>(0))?);
                        }
                    }
                    page["name"] = verified["name"].clone();
                    page["project"] = json!(project);
                    page["live"] = json!(false);
                    page["chat_session"] = dialog::describe(db, &project)?;
                    Ok(page)
                }
                replay::Chat::Ask { grant, key, text } => {
                    dialog::enqueue(db, root, &project, grant, key, text)
                }
                replay::Chat::StopSession { grant } => dialog::stop(db, &project, &grant),
                _ => Err("unsupported workspace action".into()),
            }
        }
    }
}

// Context is derived from completed live turns. Never use ordinary posts,
// simulated answers, failed turns or edited text as provider history.
fn context(db: &Connection, id: &str) -> Result<Value> {
    if !exists(db, "chat_exchange")? {
        return Ok(json!([]));
    }
    let filter = if exists(db, "workspace_job")? {
        "AND NOT EXISTS(SELECT 1 FROM assignment j WHERE j.project=e.project AND j.token=u.token AND json_extract(j.job,'$.operation') IN ('proposal','edit'))"
    } else {
        ""
    };
    let mut query=db.prepare(&format!("SELECT u.body,a.body FROM chat_exchange e
      JOIN message_event u ON u.project=e.project AND u.position=e.source
      JOIN message_event a ON a.project=e.project AND a.position=e.reply
      WHERE e.project=? AND u.revision=1 AND a.revision=1 AND u.body IS NOT NULL AND a.body IS NOT NULL
      {filter} ORDER BY e.source DESC LIMIT 2"))?;
    let mut pairs = query
        .query_map([id], |r| {
            Ok([r.get::<_, String>(0)?, r.get::<_, String>(1)?])
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    pairs.reverse();
    Ok(json!(pairs))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    action: dialog::Owner,
    context_digest: Option<String>,
}

fn owner(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    mut request: Envelope,
) -> Result<Value> {
    use dialog::Owner;
    member(db, anchor, id)?;
    open(db, id)?;
    // One encrypted ledger stays bound to the original account and project.
    // Translate its global sequence to the selected project's local sequence
    // under the catalog lock. No per-project reset of the allowance.
    let offset: i64 = if exists(db, "chat_grant")? {
        db.query_row(
            "SELECT coalesce(sum(serial),0) FROM chat_grant WHERE project<>?",
            [id],
            |r| r.get(0),
        )?
    } else {
        0
    };
    let inspect = matches!(request.action, Owner::Inspect);
    let pairs = context(db, id)?;
    let stamp = super::digest(&serde_json::to_vec(&pairs)?);
    if matches!(
        request.action,
        Owner::Open { .. } | Owner::Claim { .. } | Owner::Finish { .. }
    ) {
        check(request.context_digest.as_ref() == Some(&stamp))?;
    }
    if let Owner::Open { .. } = request.action {
        if exists(db, "commit_job")? {
            check(!db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE state IN ('sending','rehearsing','interrupted'))",[],|r|r.get::<_,bool>(0))?)?;
        }
        if exists(db, "chat_grant")? {
            check(db.query_row("SELECT NOT EXISTS(SELECT 1 FROM chat_grant WHERE project<>? AND
              (phase IN ('sending','interrupted') OR (phase IN ('ready','queued') AND expires>CAST(strftime('%s','now') AS INTEGER))))",[id],|r|r.get(0))?)?;
        }
        // Conservatively withdraw later answers and revoke a current grant
        // when a previous exchange that could have informed it is removed.
        let install = !exists(db, "chat_grant")?;
        let tx = db.transaction()?;
        if install {
            tx.execute_batch(dialog::SCHEMA)?;
        }
        tx.execute_batch("CREATE TRIGGER IF NOT EXISTS revoke_workspace_context AFTER UPDATE OF body ON message_event
          WHEN old.body IS NOT NULL AND new.body IS NULL AND EXISTS(
            SELECT 1 FROM chat_exchange WHERE project=old.project AND (source=old.position OR reply=old.position))
          BEGIN
            UPDATE chat_grant SET stopped=1,phase=CASE WHEN phase='sending' THEN phase ELSE 'closed' END WHERE project=old.project;
            UPDATE message_event SET body=NULL,content_digest=NULL WHERE project=old.project AND body IS NOT NULL
              AND position IN (SELECT reply FROM chat_exchange WHERE project=old.project AND reply>old.position);
          END;")?;
        history::commit(tx)?;
    }
    match &mut request.action {
        Owner::Open { serial, .. } | Owner::Claim { serial, .. } | Owner::Finish { serial, .. } => {
            *serial = serial.checked_sub(offset).ok_or("counter")?;
            check(*serial >= 0)?;
        }
        _ => {}
    }
    let mut result = dialog::scoped_owner(db, root, anchor, id, request.action)?;
    if let Some(local) = result["serial"].as_i64() {
        result["serial"] = json!(local.checked_add(offset).ok_or("counter")?);
    }
    if inspect {
        result["pairs"] = pairs;
        result["context_digest"] = json!(stamp);
        result["project"] = json!(id);
    }
    Ok(result)
}

pub(super) fn run() -> Result<Value> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, anchor, rest @ ..] = args.as_slice() else {
        return Err("arguments".into());
    };
    let bytes = input::read_frame(if mode == "--workspace" {
        LIMIT
    } else {
        history::FRAME
    })?;
    let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
    check(enabled)?;
    open(&db, anchor)?;
    check(super::browser::state(&db, anchor)? == "answered")?;
    match (mode.as_str(), rest) {
        ("--workspace", []) => web(&mut db, &root, anchor, serde_json::from_slice(&bytes)?),
        ("--workspace-session", [id]) => {
            owner(&mut db, &root, anchor, id, serde_json::from_slice(&bytes)?)
        }
        _ => Err("arguments".into()),
    }
}
