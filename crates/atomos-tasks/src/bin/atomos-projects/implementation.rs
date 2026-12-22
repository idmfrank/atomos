//! Test and publish a new or revised function under one assignment.
use super::super::{artifacts, digest, mkdir};
use super::{changes, check, execution, history, open, repository, space, workspace, Result};
use rusqlite::{params, Connection};
use rustix::fs::{renameat_with, RenameFlags, CWD};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    path::Path,
};

#[path = "commit.rs"]
pub(crate) mod commit;
#[path = "edit.rs"]
pub(crate) mod edit;
#[path = "planning.rs"]
pub(crate) mod planning;
#[path = "proposal.rs"]
pub(crate) mod proposal;
#[path = "rules.rs"]
mod rules;

fn resolve(db: &Connection, id: &str, change: &str, checkout: &Path, ai: bool) -> Result<Plan> {
    if ai {
        proposal::resolve(db, id, change, checkout)
    } else {
        plan(db, id, change, checkout)
    }
}

struct Plan {
    package: String,
    base: (String, String),
    target: String,
    revision: i64,
    code: rules::Program,
}

fn plan(db: &Connection, id: &str, change: &str, checkout: &Path) -> Result<Plan> {
    let (draft, revision, decision) = changes::published(db, id, change, checkout)?;
    let package = format!("rule_{}", draft.key().replace('-', "_"));
    let code = rules::compile(&draft)?;
    let base = repository::base(checkout)?;
    let target = digest(&serde_json::to_vec(&(
        "rule-python-v1",
        id,
        change,
        revision,
        decision,
        &base,
        &package,
        &code.files,
    ))?);
    Ok(Plan {
        package,
        base,
        target,
        revision,
        code,
    })
}

fn task(id: &str, change: &str, target: &str) -> String {
    digest(format!("implement-v1/{id}/{change}/{target}").as_bytes())[..32].into()
}

fn available(p: &Plan, checkout: &Path) -> Result<()> {
    check(artifacts::missing(&checkout.join(&p.package))?)?;
    repository::untracked(checkout, &p.package, &p.package)
}

pub(super) fn preview(db: &Connection, id: &str, change: &str, checkout: &Path) -> Result<Value> {
    let p = plan(db, id, change, checkout)?;
    let token = task(id, change, &p.target);
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspace_job WHERE project=? AND token=?)",
        params![id, token],
        |r| r.get(0),
    )? {
        return Ok(json!({"task":token}));
    }
    available(&p, checkout)?;
    let epoch = workspace::trash_revision(db, id)?;
    Ok(
        json!({"target":p.target,"epoch":epoch,"path":p.package,"revision":p.revision,
              "reference":p.base.0,"commit":p.base.1,"examples":p.code.examples,"files":p.code.files}),
    )
}

pub(super) fn assign(
    db: &mut Connection,
    root: &Path,
    id: &str,
    change: String,
    target: String,
    epoch: i64,
) -> Result<Value> {
    check(workspace::trash_revision(db, id)? == epoch)?;
    let k = task(id, &change, &target);
    let review = preview(db, id, &change, &root.join(id).join("checkout"))?;
    if review["task"] == k {
        return execution::apply(db, root, id, &k, execution::Action::Status {});
    }
    check(review["target"] == target)?;
    space(root)?;
    execution::submit(
        db,
        root,
        id,
        &k,
        execution::Job::Implement {
            change,
            target,
            epoch,
        },
        true,
    )
}

fn matches(path: &Path, p: &Plan, pin: &str) -> Result<()> {
    check(
        repository::directory(path)? == pin
            && fs::read_dir(path)?
                .take(3)
                .collect::<std::io::Result<Vec<_>>>()?
                .len()
                == 2,
    )?;
    artifacts::check_files(path, &p.code.files)
}

fn report(p: &Plan) -> Value {
    json!({"path":p.package,"revision":p.revision,"commit":p.base.1,"examples":p.code.examples,
           "boundary":p.code.boundary,"files_sha256":digest(json!(p.code.files).to_string().as_bytes())})
}

// The assignment lock spans each dispatch. A staged receipt records successful
// tests and the original directory identity before any visible rename.
pub(crate) fn run(
    db: &mut Connection,
    root: &Path,
    id: &str,
    k: &str,
    job: &execution::Job,
    prior: Option<&str>,
) -> Result<String> {
    let (change, target, epoch, ai) = match job {
        execution::Job::Implement {
            change,
            target,
            epoch,
        } => (change, target, epoch, false),
        execution::Job::Proposal {
            change,
            target,
            epoch,
        } => (change, target, epoch, true),
        execution::Job::Edit {
            change,
            target,
            epoch,
            ai,
            ..
        } => (change, target, epoch, *ai),
        _ => return Err("job".into()),
    };
    let anchor: String = db.query_row(
        "SELECT anchor FROM workspace_scope JOIN workspace_job ON token=? AND project=?",
        params![k, id],
        |r| r.get(0),
    )?;
    check(super::enabled(db, &anchor)?)?;
    workspace::member(db, &anchor, id)?;
    check(workspace::trash_revision(db, id)? == *epoch && k == task(id, change, target))?;
    let checkout = root.join(id).join("checkout");
    check(
        db.query_row("SELECT checkout FROM project WHERE id=?", [id], |r| {
            r.get::<_, String>(0)
        })? == checkout.to_str().ok_or("root")?,
    )?;
    if let execution::Job::Edit { .. } = job {
        return match edit::run(db, root, id, k, job, prior) {
            Err(e) if e.is::<proposal::Rejected>() => Ok("rejected".into()),
            other => other,
        };
    }
    let p = match resolve(db, id, change, &checkout, ai) {
        Err(e) if e.is::<proposal::Rejected>() => return Ok("rejected".into()),
        answer => answer?,
    };
    check(*target == p.target)?;
    let stage = root.join(format!(".rule-{k}"));
    let destination = checkout.join(&p.package);
    let mut receipt = report(&p);
    let pin = if let Some(saved) = prior {
        // No automatic second test after an interrupted dispatch.
        let saved: Value = serde_json::from_str(saved)?;
        check(saved["report"] == receipt)?;
        saved["pin"].as_str().ok_or("identity")?.to_owned()
    } else {
        available(&p, &checkout)?;
        check(artifacts::missing(&stage)?)?;
        if let Some(index) = p.code.test()? {
            receipt["failed_case"] = json!(index);
            return Ok(receipt.to_string());
        }
        mkdir(&stage)?;
        let pin = repository::directory(&stage)?;
        artifacts::write_files(&stage, &p.code.files)?;
        File::open(&stage)?.sync_all()?;
        matches(&stage, &p, &pin)?;
        let tx = db.transaction()?;
        check(tx.execute("UPDATE assignment SET evidence=? WHERE project=? AND token=? AND state='running' AND evidence='unconfirmed'",
            params![json!({"pin":pin,"report":receipt}).to_string(),id,k])?==1)?;
        history::commit(tx)?;
        pin
    };
    open(db, id)?;
    let current = resolve(db, id, change, &checkout, ai)?;
    check(current.target == *target && current.code.files == p.code.files)?;
    if !artifacts::missing(&stage)? {
        matches(&stage, &p, &pin)?;
        available(&p, &checkout)?;
        space(root)?;
        check(repository::base(&checkout)? == p.base)?;
        renameat_with(CWD, &stage, CWD, &destination, RenameFlags::NOREPLACE)?;
    }
    matches(&destination, &p, &pin)?;
    File::open(&checkout)?.sync_all()?;
    File::open(root)?.sync_all()?;
    receipt["passed"] = json!(p.code.examples + p.code.boundary);
    Ok(receipt.to_string())
}

pub(super) fn verify(
    db: &Connection,
    id: &str,
    change: &str,
    checkout: &Path,
    ai: bool,
) -> Result<Value> {
    let p = resolve(db, id, change, checkout, ai)?;
    let k = task(id, change, &p.target);
    let evidence: String = db.query_row(
        "SELECT evidence FROM assignment JOIN workspace_job USING(project,token)
        WHERE project=? AND token=? AND state='completed'",
        params![id, k],
        |r| r.get(0),
    )?;
    let mut expected = report(&p);
    expected["passed"] = json!(p.code.examples + p.code.boundary);
    check(serde_json::from_str::<Value>(&evidence)? == expected)?;
    let path = checkout.join(&p.package);
    matches(&path, &p, &repository::directory(&path)?)?;
    Ok(json!({"path":p.package,"files":p.code.files}))
}
