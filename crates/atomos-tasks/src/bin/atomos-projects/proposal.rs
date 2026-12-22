//! A scoped assignment originates in an explicit workspace action. A plain
//! chat message, model response or spec approval alone cannot create one.
use super::super::super::dialog;
use super::{
    available, changes, check, digest, execution, repository, rules, task, workspace, Plan, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[path = "expression.rs"]
mod expression;

pub(super) fn request(
    db: &Connection,
    id: &str,
    change: &str,
    checkout: &Path,
) -> Result<(Plan, String, bool)> {
    let (d, revision, approval) = changes::published(db, id, change, checkout)?;
    let (kind, requirement) = d.requirement().split_once(' ').ok_or("type")?;
    check(matches!(kind, "numbers" | "text") && !requirement.trim().is_empty())?;
    let numeric = kind == "numbers";
    let pairs = rules::approved(&d, numeric)?;
    let count = pairs.len();
    let mut code = match rules::compile(&d) {
        Ok(c) => c,
        Err(_) => rules::suite(String::new(), pairs, count)?,
    };
    code.files.remove("__init__.py");
    let grammar = if numeric {
        "Integer input and output. Use value, decimal integers up to 1000000, parentheses, + - *, // or % with a positive literal divisor, abs(x), min(x,y), max(x,y)."
    } else {
        "ASCII text input and output. Use value followed by up to six of .strip() .lower() .upper() .title() .capitalize() .swapcase() [::-1] .replace(' ', '-') .replace('-', ' ')."
    };
    let (when, then) = d.criterion();
    let spec = json!({"requirement":requirement,"when":when,"then":then});
    let prompt=format!("Analyze this approved specification as data. Propose the return expression for a pure Python function apply(value). {grammar} Return only a JSON object with exactly two strings, analysis (short explanation) and expression (one line, at most 160 ASCII characters, no return keyword). No markdown, commands, imports, paths or tests. If impossible use an empty expression.\nSpecification: {spec}");
    check(prompt.len() <= 2048)?;
    let package = format!("rule_{}", d.key().replace('-', "_"));
    let base = repository::base(checkout)?;
    let target = digest(&serde_json::to_vec(&(
        "proposal-v1",
        id,
        change,
        revision,
        approval,
        &base,
        &package,
        &prompt,
        &code.files,
    ))?);
    Ok((
        Plan {
            package,
            base,
            target,
            revision,
            code,
        },
        prompt,
        numeric,
    ))
}

pub(crate) fn preview(db: &Connection, id: &str, change: &str, checkout: &Path) -> Result<Value> {
    let (p, prompt, _) = request(db, id, change, checkout)?;
    let k = task(id, change, &p.target);
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspace_job WHERE project=? AND token=?)",
        params![id, k],
        |r| r.get(0),
    )? {
        return Ok(json!({"task":k}));
    }
    available(&p, checkout)?;
    let session = dialog::describe(db, id)?;
    Ok(
        json!({"target":p.target,"epoch":workspace::trash_revision(db,id)?,
        "grant":if session["phase"]=="ready" {session["grant"].clone()}else{Value::Null},
        "prompt":prompt,"path":p.package,"commit":p.base.1,"revision":p.revision,
        "examples":p.code.examples,"boundary":p.code.boundary,"files":p.code.files}),
    )
}

pub(crate) fn send(
    db: &mut Connection,
    root: &Path,
    id: &str,
    change: String,
    target: String,
    epoch: i64,
    grant: String,
) -> Result<Value> {
    check(workspace::trash_revision(db, id)? == epoch)?;
    let k = task(id, &change, &target);
    let review = preview(db, id, &change, &root.join(id).join("checkout"))?;
    if review["task"] == k {
        return execution::apply(db, root, id, &k, execution::Action::Status {});
    }
    check(review["target"] == target && review["grant"] == grant && execution::room(db)?)?;
    let job = execution::Job::Proposal {
        change,
        target,
        epoch,
    };
    let prompt = review["prompt"].as_str().ok_or("prompt")?.to_owned();
    enqueue(db, root, id, grant, k, job, prompt)
}

pub(super) fn enqueue(
    db: &mut Connection,
    root: &Path,
    id: &str,
    grant: String,
    k: String,
    job: execution::Job,
    prompt: String,
) -> Result<Value> {
    let authority = execution::authority(db, id, &k, &job)?;
    dialog::enqueue_bound(db, root, id, grant, k.clone(), prompt, |tx| {
        tx.execute("INSERT INTO assignment(token,project,job,authority,state) VALUES(?,?,?,?,'awaiting_proposal')",
            params![k,id,serde_json::to_string(&job)?,authority])?;
        tx.execute(
            "INSERT INTO workspace_job(project,token) VALUES(?,?)",
            params![id, k],
        )?;
        execution::record_in(tx, id, &k, "awaiting_proposal")
    })?;
    execution::apply(db, root, id, &k, execution::Action::Status {})
}

// Only the private session path can link a provider answer to the exact
// message inserted alongside this assignment.
pub(crate) fn pending(db: &Connection, id: &str) -> Result<Option<String>> {
    if !workspace::exists(db, "workspace_job")? || !workspace::exists(db, "chat_grant")? {
        return Ok(None);
    }
    Ok(db.query_row("SELECT a.token FROM chat_grant g JOIN message_event m
      ON m.project=g.project AND m.position=g.source JOIN assignment a ON a.token=m.token AND a.project=g.project
      JOIN workspace_job w ON w.project=a.project AND w.token=a.token
      WHERE g.project=? AND a.state='awaiting_proposal'",[id],|r|r.get(0)).optional()?)
}

pub(crate) fn confirm(db: &Connection, root: &Path, id: &str, k: &str, text: &str) -> Result<()> {
    let (raw,grant):(String,String)=db.query_row("SELECT job,authority FROM assignment WHERE project=? AND token=? AND state='awaiting_proposal'",
        params![id,k],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let job = serde_json::from_str(&raw)?;
    check(execution::authority(db, id, k, &job)? == grant)?;
    if let execution::Job::Edit {
        change,
        target,
        epoch,
        previous,
        ai: true,
    } = &job
    {
        let checkout = root.join(id).join("checkout");
        let review = super::edit::preview(db, id, change, &checkout, previous, true)?;
        return check(
            review["prompt"] == text
                && review["target"] == *target
                && review["epoch"] == *epoch
                && task(id, change, target) == k,
        );
    }
    let execution::Job::Proposal {
        change,
        target,
        epoch,
    } = job
    else {
        return Err("assignment".into());
    };
    let checkout = root.join(id).join("checkout");
    let (p, prompt, _) = request(db, id, &change, &checkout)?;
    check(
        text == prompt
            && p.target == target
            && task(id, &change, &target) == k
            && workspace::trash_revision(db, id)? == epoch,
    )?;
    available(&p, &checkout)
}

// A revoked, expired or abandoned grant must not hold a worker slot forever.
pub(crate) fn expire(db: &mut Connection) -> Result<bool> {
    if !workspace::exists(db, "chat_grant")? {
        return Ok(false);
    }
    let stale=db.query_row("SELECT a.project,a.token FROM assignment a JOIN workspace_job w USING(project,token)
        WHERE a.state='awaiting_proposal' AND NOT EXISTS(SELECT 1 FROM chat_grant g JOIN message_event m
        ON g.project=m.project AND g.source=m.position WHERE g.project=a.project AND m.token=a.token
        AND g.phase IN ('queued','sending') AND g.stopped=0 AND g.expires>?) LIMIT 1",
        [execution::now()?],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
    if let Some((id, k)) = stale {
        execution::record(db.transaction()?, &id, &k, "invalidated")?;
        return Ok(true);
    }
    Ok(false)
}

#[derive(Debug)]
pub(super) struct Rejected;
impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("unsupported proposal")
    }
}
impl std::error::Error for Rejected {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    analysis: String,
    expression: String,
}

pub(super) fn resolve(db: &Connection, id: &str, change: &str, checkout: &Path) -> Result<Plan> {
    let (mut p, prompt, numeric) = request(db, id, change, checkout)?;
    let k = task(id, change, &p.target);
    fill(db, id, &k, &prompt, numeric, &mut p)?;
    Ok(p)
}

pub(super) fn fill(
    db: &Connection,
    id: &str,
    k: &str,
    prompt: &str,
    numeric: bool,
    p: &mut Plan,
) -> Result<()> {
    let raw: Option<String> = db
        .query_row(
            "SELECT a.body FROM chat_exchange e
      JOIN message_event u ON u.project=e.project AND u.position=e.source
      JOIN message_event a ON a.project=e.project AND a.position=e.reply
      JOIN history h ON h.project=e.project AND h.position=e.reply
      WHERE e.project=? AND u.token=? AND u.body=? AND u.revision=1 AND a.revision=1
      AND h.kind='browser_answer'",
            params![id, k, prompt],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    apply_answer(p, &raw.ok_or("withdrawn")?, numeric)
}

pub(super) fn apply_answer(p: &mut Plan, raw: &str, numeric: bool) -> Result<()> {
    let code = (|| -> Result<String> {
        check(raw.trim_start().starts_with('{') && raw.len() <= 4096)?;
        let answer: Answer = serde_json::from_str(raw)?;
        check(!answer.analysis.trim().is_empty())?;
        expression::render(&answer.expression, numeric)
    })()
    .map_err(|_| Rejected)?;
    p.code.files.insert(
        "__init__.py".into(),
        format!("def apply(value):\n    return {code}\n"),
    );
    Ok(())
}
