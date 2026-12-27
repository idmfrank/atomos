//! A plan is a private suggestion. Replies are ordinary owner messages. The
//! resulting backlog is deliberately separate from every executable queue.
use super::{check, digest, history, space, validate, workspace, Plan, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[path = "delegated.rs"]
pub(crate) mod delegated;

const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS project_plan(
 project TEXT NOT NULL, source INTEGER NOT NULL, binding TEXT NOT NULL UNIQUE,
 receipt TEXT NOT NULL UNIQUE, response TEXT NOT NULL, input INTEGER NOT NULL, output INTEGER NOT NULL,
 saved TEXT, PRIMARY KEY(project,source),
 FOREIGN KEY(project,source) REFERENCES planning_turn(project,position)
) STRICT;
CREATE TABLE IF NOT EXISTS plan_reply(
 project TEXT NOT NULL, source INTEGER NOT NULL, question INTEGER NOT NULL,
 position INTEGER NOT NULL, PRIMARY KEY(project,source,question), UNIQUE(project,position),
 FOREIGN KEY(project,position) REFERENCES message_event(project,position),
 FOREIGN KEY(project,source) REFERENCES project_plan(project,source) ON DELETE CASCADE
) STRICT;
CREATE TABLE IF NOT EXISTS planned_task(
 project TEXT NOT NULL, source INTEGER NOT NULL, ordinal INTEGER NOT NULL,
 requirement TEXT NOT NULL, action TEXT NOT NULL, acceptance TEXT NOT NULL,
 dependencies TEXT NOT NULL, state TEXT NOT NULL CHECK(state='planned'),
 PRIMARY KEY(project,source,ordinal),
 FOREIGN KEY(project,source) REFERENCES project_plan(project,source) ON DELETE CASCADE
) STRICT;
CREATE TRIGGER IF NOT EXISTS withdraw_project_plan AFTER UPDATE OF body ON message_event
WHEN OLD.body IS NOT NULL AND NEW.body IS NULL BEGIN
 DELETE FROM project_plan WHERE project=NEW.project AND
 (source=NEW.position OR source IN (SELECT source FROM plan_reply
 WHERE project=NEW.project AND position=NEW.position));
END;";

// The operator verifies the private result against its independent claim.
// A matching structure alone is never proof of origin or approval.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Import {
    binding: String,
    expected_task: String,
    receipt: Receipt,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    source: String,
    simulated: bool,
    verified: bool,
    outcome: String,
    input: i64,
    output: i64,
    plan: Plan,
}
pub(super) fn install(
    db: &mut Connection,
    id: &str,
    pos: i64,
    binding: &str,
    text: &str,
    import: Import,
) -> Result<Value> {
    let r = import.receipt;
    check(
        import.binding == binding
            && import.expected_task == r.source
            && r.source.len() == 64
            && r.source
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            && r.outcome == "answered"
            && !r.simulated
            && !r.verified
            && (1..=922000).contains(&r.input)
            && (1..=128000).contains(&r.output),
    )?;
    let raw = serde_json::to_string(&r.plan)?;
    let plan = validate(text, &raw)?;
    let tx = db.transaction()?;
    tx.execute_batch(SCHEMA)?;
    if workspace::exists(&tx, "planner_context")? {
        tx.execute_batch("CREATE TRIGGER IF NOT EXISTS withdraw_joined_project_plan AFTER UPDATE OF body ON message_event
            WHEN OLD.body IS NOT NULL AND NEW.body IS NULL BEGIN
            DELETE FROM project_plan WHERE project=NEW.project AND source IN
              (SELECT position FROM planner_context WHERE project=NEW.project AND earlier=NEW.position);
            END;")?;
    }

    check(tx.query_row(
        "SELECT count(*)<128 FROM project_plan WHERE project=?",
        [id],
        |r| r.get(0),
    )?)?;
    tx.execute("INSERT INTO project_plan(project,source,binding,receipt,response,input,output) VALUES(?,?,?,?,?,?,?)",
    params![id,pos,binding,r.source,raw,r.input,r.output])?;
    super::worker::finish(&tx, id, binding, "planned")?;
    history::commit(tx)?;
    Ok(
        json!({"state":"imported","questions":plan.questions.len(),"tasks":plan.tasks.len(),"authorized_requests":0}),
    )
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Review {
    source: i64,
    target: String,
}

struct Thread {
    plan: Plan,
    replies: Vec<(i64, String)>,
    review: Review,
    saved: Option<String>,
    input: i64,
    output: i64,
}
fn head(db: &Connection, id: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?)
}
fn load(db: &Connection, id: &str, source: i64) -> Result<Thread> {
    let (raw, text, receipt, saved, input, output): (
        String,
        String,
        String,
        Option<String>,
        i64,
        i64,
    ) = db.query_row(
        "SELECT p.response,m.body,p.receipt,p.saved,p.input,p.output FROM project_plan p
 JOIN message_event m ON m.project=p.project AND m.position=p.source
 WHERE p.project=? AND p.source=?",
        params![id, source],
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
    let text = super::resume::source(db, id, source, &text)?;
    let plan = validate(&text, &raw)?;
    let mut stmt = db.prepare(
        "SELECT position,body FROM plan_reply JOIN message_event USING(project,position)
 WHERE project=? AND source=? ORDER BY question",
    )?;
    let replies = stmt
        .query_map(params![id, source], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    check(replies.len() <= plan.questions.len())?;
    let target = digest(&serde_json::to_vec(&(
        "task-review-v1",
        id,
        source,
        head(db, id)?,
        workspace::trash_revision(db, id)?,
        receipt,
        text,
        raw,
        &replies,
    ))?);
    Ok(Thread {
        plan,
        replies,
        review: Review { source, target },
        saved,
        input,
        output,
    })
}
pub(in crate::work) fn view(
    db: &Connection,
    id: &str,
    cursor: &str,
    current: bool,
) -> Result<Option<Value>> {
    if !workspace::exists(db, "project_plan")? {
        return Ok(None);
    }
    at(
        db,
        id,
        history::position(id, cursor, head(db, id)?)?,
        current,
    )
}

// Historical rows show the question asked then. An explicit "Continue here"
// selects the latest unanswered question, including after unrelated messages.
pub(in crate::work) fn at(
    db: &Connection,
    id: &str,
    pos: i64,
    current: bool,
) -> Result<Option<Value>> {
    let link: Option<(i64, i64)> = db
        .query_row(
            "SELECT source,0 FROM project_plan WHERE project=?1 AND source=?2
 UNION ALL SELECT source,question+1 FROM plan_reply WHERE project=?1 AND position=?2",
            params![id, pos],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((source, index)) = link else {
        return Ok(None);
    };
    let t = load(db, id, source)?;
    let n = if current {
        t.replies.len()
    } else {
        index as usize
    };
    let question = t.plan.questions.get(n);
    let state = if question.is_some() {
        "question"
    } else if t.saved.is_some() {
        "saved"
    } else {
        "review"
    };
    let mut out = json!({"route":"discussion","state":state,"verified":false,"authorized_requests":0,
 "question":question,"number":n+1,"count":t.plan.questions.len()});
    if pos == source || current || question.is_none() {
        out["proposal"] = json!(t.plan);
        out["usage"] = json!({"input":t.input,"output":t.output});
    }
    if question.is_none() {
        out["answers"] = json!(t.replies.iter().map(|r| &r.1).collect::<Vec<_>>());
    }
    if question.is_none() && workspace::exists(db, "commit_job")? {
        if let Some(saved) = &t.saved {
            let state: Option<String> = db
                .query_row(
                    "SELECT state FROM commit_job WHERE project=? AND change_key IN (?,?,?,?)",
                    params![
                        id,
                        format!("application:{source}"),
                        format!("records:{source}"),
                        format!("program:{source}"),
                        format!("utility:{source}")
                    ],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(state) = state {
                out["build_state"] = json!(state);
            } else if current {
                out["build"] = json!({"source":source,"saved":saved});
            }
        }
    }
    if t.input == 0 && t.output == 0 {
        out["local_plan"] = json!(true);
    }
    if let Some((alias, state)) = delegated::approval(db, id, source)? {
        out["approved_by"] = json!(alias);
        out["local_state"] = json!(state);
        if state != "planned" {
            out.as_object_mut().unwrap().remove("build");
        }
    }
    if current && t.saved.is_none() {
        out["review"] = json!(t.review);
    }
    Ok(Some(out))
}

pub(in crate::work) fn answer(
    db: &mut Connection,
    root: &Path,
    id: &str,
    review: &Review,
    key: String,
    text: String,
) -> Result<Value> {
    let t = load(db, id, review.source)?;
    let n = t.replies.len();
    check(t.review == *review && t.saved.is_none() && n < t.plan.questions.len())?;
    if text.trim().is_empty() || text.len() > 256 || text.chars().any(char::is_control) {
        return Ok(json!({"state":"revise"}));
    }
    check(!db.query_row(
        "SELECT EXISTS(SELECT 1 FROM message_event WHERE token=?)",
        [&key],
        |r| r.get::<_, bool>(0),
    )?)?;
    history::write(
        db,
        root,
        id,
        head(db, id)?,
        history::Action::Post { key, text },
        |tx, pos| {
            tx.execute(
                "INSERT INTO plan_reply VALUES(?,?,?,?)",
                params![id, review.source, n, pos],
            )?;
            Ok(())
        },
    )
}

pub(in crate::work) fn save(
    db: &mut Connection,
    root: &Path,
    id: &str,
    review: &Review,
) -> Result<Value> {
    space(root)?;
    let tx = db.transaction()?;
    let t = load(&tx, id, review.source)?;
    check(t.replies.len() == t.plan.questions.len())?;
    let count = t.plan.tasks.len();
    if let Some(saved) = t.saved {
        check(saved == review.target)?;
    } else {
        check(t.review == *review)?;
        persist(&tx, id, review, &t.plan)?;
        history::commit(tx)?;
    }
    Ok(json!({"state":"saved","tasks":count,"authorized_requests":0}))
}

fn persist(tx: &Connection, id: &str, review: &Review, plan: &Plan) -> Result<()> {
    crate::work::queue::stamp(tx, id, "step", &review.source.to_string())?;
    for (i, task) in plan.tasks.iter().enumerate() {
        tx.execute(
            "INSERT INTO planned_task VALUES(?,?,?,?,?,?,?,'planned')",
            params![
                id,
                review.source,
                i + 1,
                task.source,
                task.action,
                task.check,
                serde_json::to_string(&task.after)?
            ],
        )?;
    }
    check(
        tx.execute(
            "UPDATE project_plan SET saved=? WHERE project=? AND source=? AND saved IS NULL",
            params![review.target, id, review.source],
        )? == 1,
    )?;
    Ok(())
}

// Compare every persisted row, including prerequisite order, with the bound proposal.
// The stable input fingerprint survives worker activity. Review also covers the current head.
pub(in crate::work) struct Assignment {
    pub(in crate::work) saved: String,
    pub(in crate::work) fingerprint: String,
    pub(in crate::work) review: String,
    pub(in crate::work) actions: Vec<(String, String, Vec<usize>)>,
    pub(in crate::work) decisions: Vec<(String, String)>,
    pub(in crate::work) sources: Vec<String>,
    pub(in crate::work) objective: String,
}

pub(in crate::work) fn assignment(db: &Connection, id: &str, source: i64) -> Result<Assignment> {
    let t = load(db, id, source)?;
    let saved = t.saved.ok_or("unsaved")?;
    check(t.replies.len() == t.plan.questions.len())?;
    let mut q = db.prepare(
        "SELECT ordinal,requirement,action,acceptance,dependencies,state
        FROM planned_task WHERE project=? AND source=? ORDER BY ordinal",
    )?;
    let mut rows = q.query(params![id, source])?;
    let mut actions = Vec::new();
    for (i, task) in t.plan.tasks.iter().enumerate() {
        let row = rows.next()?.ok_or("missing task")?;
        check(
            row.get::<_, usize>(0)? == i + 1
                && row.get::<_, String>(1)? == task.source
                && row.get::<_, String>(2)? == task.action
                && row.get::<_, String>(3)? == task.check
                && row.get::<_, String>(4)? == serde_json::to_string(&task.after)?
                && row.get::<_, String>(5)? == "planned",
        )?;
        actions.push((task.action.clone(), task.check.clone(), task.after.clone()));
    }
    check(rows.next()?.is_none())?;
    let (binding, receipt): (String, String) = db.query_row(
        "SELECT binding,receipt FROM project_plan WHERE project=? AND source=?",
        params![id, source],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let fingerprint = digest(&serde_json::to_vec(&(
        &saved, binding, receipt, &t.plan, &t.replies,
    ))?);
    Ok(Assignment {
        saved,
        fingerprint,
        review: t.review.target,
        actions,
        decisions: t
            .plan
            .questions
            .into_iter()
            .zip(t.replies.into_iter().map(|r| r.1))
            .collect(),
        sources: t.plan.tasks.into_iter().map(|t| t.source).collect(),
        objective: t.plan.objective,
    })
}
