//! Owner-only publication channel. No transport or credentials in the catalog.
use super::{
    check, github_sync, history, log, open, preflight, proposal, repository, resolve, space,
    workspace, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS github_binding(
 project TEXT PRIMARY KEY REFERENCES project(id),repository TEXT UNIQUE COLLATE NOCASE NOT NULL,
 policy TEXT NOT NULL,revision INTEGER NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS github_delivery(
 task TEXT PRIMARY KEY REFERENCES commit_job(task),project TEXT NOT NULL REFERENCES project(id),
 policy TEXT NOT NULL,state TEXT NOT NULL) STRICT;";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Link {
        repository: String,
    },
    Offer {
        repository: String,
        base: String,
    },
    ConfigureMerge {
        branch: Option<String>,
    },
    CheckDefault {
        branch: String,
        task: String,
        oid: String,
    },
    Withdraw,
    Revoke,
    Next,
    ClaimMerge {
        task: String,
        oid: String,
    },
    FinishMerge {
        task: String,
        oid: String,
        tip: Option<String>,
        envelope: Option<String>,
    },
    SyncDefault {
        task: String,
        tip: String,
        envelope: Option<String>,
    },
    Claim {
        task: String,
        oid: String,
    },
    Finish {
        task: String,
        oid: String,
        outcome: String,
        readme_sha256: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    project: String,
    policy: String,
    action: Action,
}

fn valid_repository(name: &str) -> bool {
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    (1..=39).contains(&owner.len())
        && (1..=100).contains(&repo.len())
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !repo.starts_with(['.', '-'])
        && !repo.ends_with('.')
        && !repo.to_ascii_lowercase().ends_with(".git")
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub(super) fn destination(db: &Connection, id: &str) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "github_binding")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT repository,policy FROM github_binding WHERE project=? AND revision=?",
            params![id, workspace::trash_revision(db, id)?],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub(super) fn enqueue(db: &Connection, project: &str, task: &str) -> Result<bool> {
    if !workspace::exists(db, "github_delivery")? {
        return Ok(false);
    }
    Ok(db.execute("UPDATE github_delivery SET state='queued'
       WHERE task=?1 AND project=?2 AND state='assigned'
       AND policy=(SELECT policy FROM github_binding WHERE project=?2 AND revision=?3)
       AND NOT EXISTS(SELECT 1 FROM commit_event WHERE task=?1 AND actor='codex')
       AND EXISTS(SELECT 1 FROM commit_job WHERE task=?1 AND state='committed' AND oid IS NOT NULL
         AND (answer IS NULL OR EXISTS(SELECT 1 FROM commit_event WHERE task=?1 AND actor='codex_live')))",
       params![task,project,workspace::trash_revision(db,project)?])?==1)
}

// Rebuild the approved payload rather than reading arbitrary files from the checkout.
fn package(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    oid: &str,
) -> Result<Value> {
    let (change,created,answer):(String,i64,Option<String>)=db.query_row(
        "SELECT change_key,created,answer FROM commit_job WHERE project=? AND task=? AND state='committed' AND oid=?",
        params![id,task,oid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let mut job = resolve(db, root, anchor, id, &change)?;
    check(job.task == task)?;
    preflight(&job)?;
    let branch = format!("refs/heads/atomos-{task}");
    let head = repository::output(
        &job.path,
        &[
            "--no-replace-objects",
            "for-each-ref",
            "--format=%(objectname)%(symref)",
            &branch,
        ],
        Some(128),
    )?;
    check(head.trim_end() == oid && job.plan.base.0 != format!("ref: {branch}"))?;
    if let Some(raw) = answer {
        check(!job.local)?;
        proposal::apply_answer(&mut job.plan, &raw, job.numeric)?;
    } else {
        check(job.local)?;
    }
    let mut files = std::collections::BTreeMap::new();
    for (name, bytes) in job.bundle.files {
        files.insert(format!("{}/{name}", job.bundle.path), bytes);
    }
    for (name, bytes) in job.plan.code.files {
        files.insert(format!("{}/{name}", job.plan.package), bytes);
    }
    super::readme::add(&job.path, &job.plan.base.1, Some(oid), &mut files)?;
    Ok(json!({"files":files,"base":job.plan.base.1,"created":created}))
}

fn check_base(path: &Path, base: &str) -> Result<()> {
    super::git::inspect(path)?;
    let head = repository::base(path)?.1;
    check(if base == "empty" {
        head == "unborn"
    } else {
        base.len() == 40 && base == head
    })
}

pub(crate) fn status(db: &Connection, id: &str) -> Result<Value> {
    if let Some((repo, _)) = destination(db, id)? {
        let mut link = json!({"linked":true,"repository":repo});
        if let Some(branch) = super::github_merge::branch(db, id)? {
            link["auto_merge"] = json!(branch);
            if let Some(tip) = github_sync::status(db, id)? {
                link["synced_tip"] = json!(tip);
            }
        }
        return Ok(link);
    }
    if workspace::exists(db, "github_offer")? {
        if let Some((repo, ticket)) = db
            .query_row(
                "SELECT repository,ticket FROM github_offer WHERE project=? AND revision=?",
                params![id, workspace::trash_revision(db, id)?],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
        {
            return Ok(json!({"linked":false,"repository":repo,"ticket":ticket}));
        }
    }
    Ok(json!({"linked":false}))
}

// The browser can consume one preconfigured destination. It never supplies a URL or policy.
pub(crate) fn connect(
    db: &mut Connection,
    root: &Path,
    path: &Path,
    id: &str,
    ticket: &str,
) -> Result<Value> {
    crate::key(ticket)?;
    space(root)?;
    let rev = workspace::trash_revision(db, id)?;
    let tx = db.transaction()?;
    let (repo, base): (String, String) = tx.query_row(
        "SELECT repository,base FROM github_offer WHERE project=? AND ticket=? AND revision=?",
        params![id, ticket, rev],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    crate::association::available(&tx, id, &repo)?;
    check_base(path, &base)?;
    check(tx.execute("INSERT INTO github_binding SELECT project,repository,policy,revision FROM github_offer WHERE project=? AND ticket=? AND revision=?",
        params![id,ticket,rev])?==1)?;
    check(
        tx.execute(
            "DELETE FROM github_offer WHERE project=? AND ticket=?",
            params![id, ticket],
        )? == 1,
    )?;
    history::commit(tx)?;
    Ok(json!({"linked":true,"repository":repo}))
}

pub(crate) fn control(anchor: &str, assigned: Option<&String>) -> Result<Value> {
    use super::super::super::super::{acquire, input};
    let Request {
        project: id,
        policy,
        action,
    } = serde_json::from_slice(&input::read_frame(28672)?)?;
    let admin_action = matches!(
        action,
        Action::ConfigureMerge { .. }
            | Action::SyncDefault { .. }
            | Action::CheckDefault { .. }
            | Action::Link { .. }
            | Action::Revoke
            | Action::Offer { .. }
            | Action::Withdraw
    );
    match assigned {
        Some(only) => check(*only == id && !admin_action)?,
        None => check(admin_action)?,
    }
    check(policy.len() == 64 && policy.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
    check(
        enabled
            && super::super::super::enabled(&db, anchor)?
            && workspace::exists(&db, "commit_job")?,
    )?;
    open(&db, anchor)?;
    workspace::registered(&db, anchor, &id)?;
    let revision = workspace::trash_revision(&db, &id)?;
    // Only a poll from the previous, correctly scoped publisher can idle.
    // Restore also advances the revision. Never reactivate the old grant.
    if matches!(action, Action::Next) && revision > 0 {
        let prior: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_binding
             WHERE project=?1 AND policy=?2 AND revision>=0 AND revision%2=0 AND revision<?3)
             AND NOT EXISTS(SELECT 1 FROM github_delivery
             WHERE project=?1 AND state IN ('queued','sending','merge_queued','merging','checking_default'))",
            params![id, policy, revision],
            |r| r.get(0),
        )?;
        if prior {
            return Ok(json!({"state":"idle"}));
        }
    }
    check(revision % 2 == 0)?;
    if let Action::Offer { repository, .. } | Action::Link { repository, .. } = &action {
        crate::association::available(&db, &id, repository)?;
        if workspace::exists(&db, "inbox_source")? {
            check(!db.query_row(
                "SELECT EXISTS(SELECT 1 FROM inbox_source WHERE repository=?)",
                [repository],
                |r| r.get::<_, bool>(0),
            )?)?;
        }
    }
    open(&db, &id)?;
    space(&root)?;
    if let Action::Offer { repository, base } = action {
        check(valid_repository(&repository) && !repository.contains(".."))?;
        check_base(&root.join(&id).join("checkout"), &base)?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS github_offer(
          project TEXT PRIMARY KEY REFERENCES project(id), repository TEXT UNIQUE COLLATE NOCASE NOT NULL,
          policy TEXT NOT NULL, revision INTEGER NOT NULL, base TEXT NOT NULL,
          ticket TEXT UNIQUE NOT NULL DEFAULT (lower(hex(randomblob(16))))) STRICT;")?;
        check(!tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_binding WHERE project=? OR repository=?)",
            params![id, repository],
            |r| r.get::<_, bool>(0),
        )?)?;
        tx.execute(
            "INSERT INTO github_offer(project,repository,policy,revision,base) VALUES(?,?,?,?,?)",
            params![id, repository, policy, revision, base],
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":"offered"}));
    }
    if let Action::Withdraw = action {
        let tx = db.transaction()?;
        check(
            tx.execute(
                "DELETE FROM github_offer WHERE project=? AND policy=?",
                params![id, policy],
            )? == 1,
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":"withdrawn"}));
    }
    if let Action::Link { repository } = action {
        if workspace::exists(&db, "github_offer")? {
            check(!db.query_row(
                "SELECT EXISTS(SELECT 1 FROM github_offer WHERE project=? OR repository=?)",
                params![id, repository],
                |r| r.get::<_, bool>(0),
            )?)?;
        }
        check(valid_repository(&repository))?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO github_binding VALUES(?,?,?,?)",
            params![id, repository, policy, revision],
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":"linked"}));
    }
    let (repo, rev): (String, i64) = db.query_row(
        "SELECT repository,revision FROM github_binding WHERE project=? AND policy=?",
        params![id, policy],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if let Action::Revoke = action {
        let tx = db.transaction()?;
        check(!tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_delivery WHERE project=? AND state IN ('sending','merging'))",
            [&id],
            |r| r.get(0),
        )?)?;
        tx.execute(
            "UPDATE github_delivery SET state='cancelled' WHERE project=? AND state IN ('queued','assigned','merge_queued','checking_default')",
            [&id],
        )?;
        super::github_merge::clear(&tx, &id)?;
        tx.execute("DELETE FROM github_binding WHERE project=?", [&id])?;
        history::commit(tx)?;
        return Ok(json!({"state":"revoked"}));
    }
    check(revision == rev && valid_repository(&repo))?;
    use super::github_merge as merge;
    if let Action::ConfigureMerge { branch } = action {
        return merge::configure(&mut db, &id, &policy, branch);
    }
    if let Action::SyncDefault {
        task,
        tip,
        envelope,
    } = action
    {
        // Upgrade only. Never promote a task branch, an older receipt or a
        // different binding to a working base.
        let tx = db.transaction()?;
        let name = merge::branch(&tx, &id)?.ok_or("not enrolled")?;
        check(github_sync::status(&tx, &id)?.is_none())?;
        let last:(String,String)=tx.query_row("SELECT m.task,m.tip FROM github_merge m JOIN github_delivery d USING(task)
          WHERE d.project=? AND d.policy=? AND m.branch=? AND d.state='merged' ORDER BY m.rowid DESC LIMIT 1",
          params![id,policy,name],|r|Ok((r.get(0)?,r.get(1)?)))?;
        check(last.0 == task && last.1 == tip)?;
        check(!tx.query_row("SELECT EXISTS(SELECT 1 FROM github_delivery WHERE project=? AND state IN ('assigned','queued','sending','merge_queued','merging','checking_default'))",[&id],|r|r.get::<_,bool>(0))?)?;
        github_sync::record(&tx, &root, &id, &task, envelope.as_deref())?;
        history::commit(tx)?;
        return Ok(json!({"state":"synchronized","tip":tip}));
    }
    if let Action::CheckDefault { branch, task, oid } = action {
        return merge::inspect(&mut db, &id, &policy, &task, &oid, &branch);
    }
    let row = db
        .query_row(
            "SELECT d.task,d.state,j.oid,j.change_key,j.state FROM github_delivery d JOIN commit_job j ON d.task=j.task
        WHERE d.project=? AND j.project=d.project AND d.policy=? AND j.state IN ('committed','verified')
        AND d.state IN ('queued','sending','merge_queued','merging','checking_default') ORDER BY d.state IN ('sending','merging') DESC,d.rowid LIMIT 1",
            params![id, policy],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((task, state, original, change, local)) = row else {
        check(matches!(action, Action::Next))?;
        return Ok(json!({"state":"idle"}));
    };
    // A document task and its tested application are sibling commits.
    // Use the saved release even during recovery, never a newer preview.
    let guide = local == "verified";
    let app = !guide && change.starts_with("records:");
    let oid = if guide {
        super::guide_delivery::oid(&db, &task)?
    } else if app {
        super::records::preview::release_oid(&db, &id, &task)?
    } else {
        original.ok_or("commit")?
    };
    let original_payload = || {
        if guide {
            super::guide_delivery::package(&db, &root, anchor, &id, &task, &oid)
        } else if app {
            super::records::preview::package(&db, root.as_path(), anchor, &id, &task, &oid)
        } else {
            package(&db, &root, anchor, &id, &task, &oid)
        }
    };
    let payload = || -> Result<Value> {
        let mut spec = original_payload()?;
        if let Some((_, tip)) = github_sync::current(&db, &id, &root.join(&id).join("checkout"))? {
            check(spec["base"] == tip)?;
            spec["synced_branch"] = json!(merge::branch(&db, &id)?.ok_or("disabled")?);
        }
        Ok(spec)
    };
    let mut result = json!({"state":state,"task":task,"oid":oid,"repository":repo});
    if app {
        result["application"] = json!(true);
    }
    if guide {
        result["guide"] = json!(true);
    }
    let mut receipt = None;
    let mut verified_tip = None;
    let mut planned = None;
    let merging = matches!(
        state.as_str(),
        "merge_queued" | "merging" | "checking_default"
    );
    if merging {
        let name = merge::pending(&db, &task, &oid)?;
        if state != "checking_default" {
            check(merge::branch(&db, &id)?.as_ref() == Some(&name))?;
        }
        result["branch"] = json!(name);
    }
    let (next, message) = match action {
        Action::Next if state == "sending" => return Ok(result),
        Action::Next => match payload() {
            Ok(payload) => {
                result["payload"] = payload;
                return Ok(result);
            }
            Err(_) => (
                "held",
                "Publication held. Recheck the approved revision, checkout and local branch."
                    .to_owned(),
            ),
        },
        Action::ClaimMerge { task: t, oid: o } => {
            check(state == "merge_queued" && t == task && o == oid)?;
            payload()?;
            (
                "merging",
                format!("Merging verified commit {oid} into the default branch of {repo}."),
            )
        }
        Action::FinishMerge {
            task: t,
            oid: o,
            tip,
            envelope,
        } => {
            check(merging && t == task && o == oid)?;
            if let Some(tip) = tip {
                check(tip.len() == 40 && tip.bytes().all(|c| c.is_ascii_hexdigit()))?;
                payload()?;
                verified_tip = Some((tip.clone(), envelope));
                (
                    "merged",
                    format!(
                        "Verified GitHub default branch at https://github.com/{repo}/commit/{tip}"
                    ),
                )
            } else {
                ("merge_held","Default branch unconfirmed. Inspect both GitHub branches and repository rules. No automatic retry.".to_owned())
            }
        }
        Action::Claim { task: t, oid: o } => {
            check(state == "queued" && task == t && o == oid)?;
            payload()?;
            (
                "sending",
                format!("Publishing tested commit {oid} to {repo} on atomos-{task}."),
            )
        }
        Action::Finish {
            task: t,
            oid: o,
            outcome,
            readme_sha256,
        } => {
            check(task == t && o == oid)?;
            if guide && outcome == "published" {
                let sha = readme_sha256.ok_or("missing readback")?;
                check(payload()?["sha256"] == sha)?;
                receipt = Some(sha);
            } else {
                check(readme_sha256.is_none())?;
            }
            match (state.as_str(), outcome.as_str()) {
                ("sending", "published") => {
                    planned = merge::branch(&db, &id)?;
                    if let Some(ref branch) = planned {
                        payload()?;
                        ("merge_queued",format!("Verified task branch at {oid}. Merge into {repo} on {branch} queued."))
                    } else {
                        ("published",format!("Verified GitHub branch atomos-{task}. https://github.com/{repo}/commit/{oid}"))
                    }
                }
                ("sending", "unknown") => (
                    "unknown",
                    "GitHub delivery uncertain. Inspect the remote branch. No automatic retry."
                        .to_owned(),
                ),
                ("queued", "held") => (
                    "held",
                    "GitHub preflight failed. Local commit preserved. No push.".to_owned(),
                ),
                ("sending" | "queued", "conflict") => (
                    "conflict",
                    "GitHub branch conflict. No replacement attempted.".to_owned(),
                ),
                _ => return Err("publication state".into()),
            }
        }
        _ => return Err("publication control".into()),
    };
    let tx = db.transaction()?;
    check(
        tx.execute(
            "UPDATE github_delivery SET state=? WHERE task=? AND state=?",
            params![next, task, state],
        )? == 1,
    )?;
    if let Some(name) = planned {
        merge::queue(&tx, &task, &oid, &name)?;
    }
    if let Some((tip, envelope)) = verified_tip {
        check(
            tx.execute(
                "UPDATE github_merge SET tip=? WHERE task=? AND oid=? AND tip IS NULL",
                params![tip, task, oid],
            )? == 1,
        )?;
        github_sync::record(&tx, &root, &id, &task, envelope.as_deref())?;
    }
    if let Some(sha) = receipt {
        super::guide_delivery::record(&tx, &task, &sha)?;
    }
    log(&tx, &id, &task, "instance", &message)?;
    history::commit(tx)?;
    Ok(json!({"state":next}))
}
