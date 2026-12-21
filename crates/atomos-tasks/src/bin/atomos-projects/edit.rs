//! A revision can only extend the last tested package in this project.
//! Run the candidate in memory. The live tree is the rollback copy until
//! both suites pass and one atomic exchange publishes source and tests.
use super::{
    artifacts, check, digest,
    execution::{self, Job},
    history, mkdir, open, plan, proposal, report, repository, rules, space, task, workspace, Plan,
    Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use rustix::fs::{renameat_with, RenameFlags, CWD};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    os::unix::fs::MetadataExt,
    path::Path,
};

type Files = BTreeMap<String, String>;
const SOURCE: &str = "__init__.py";
const TESTS: &str = "tests.py";

// Only the newest successful receipt per package can be selected. Never
// accept an arbitrary path, code, regression data or command from the UI.
fn latest(db: &Connection, id: &str) -> Result<BTreeMap<String, (String, Value)>> {
    let mut q = db.prepare(
        "SELECT a.token,a.job,a.evidence FROM assignment a
        JOIN workspace_job w USING(project,token) WHERE project=? AND a.state='completed'
        ORDER BY a.rowid DESC LIMIT 128",
    )?;
    let mut result = BTreeMap::new();
    let mut rows = q.query([id])?;
    while let Some(r) = rows.next()? {
        let job: Job = serde_json::from_str(&r.get::<_, String>(1)?)?;
        if matches!(
            job,
            Job::Implement { .. } | Job::Proposal { .. } | Job::Edit { .. }
        ) {
            let receipt: Value = serde_json::from_str(&r.get::<_, String>(2)?)?;
            let name = receipt["path"].as_str().ok_or("package")?;
            check(
                name.starts_with("rule_")
                    && name.len() <= 37
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            )?;
            result
                .entry(name.to_owned())
                .or_insert((r.get(0)?, receipt));
        }
    }
    Ok(result)
}

pub(crate) fn sources(db: &Connection, id: &str) -> Result<Value> {
    let items = latest(db, id)?
        .into_iter()
        .map(|(path, (previous, r))| json!({"path":path,"previous":previous,"tests":r["passed"]}))
        .collect::<Vec<_>>();
    Ok(json!({"sources":items}))
}

fn read_file(path: &Path) -> Result<String> {
    let m = path.symlink_metadata()?;
    check(
        m.is_file()
            && m.uid() == rustix::process::geteuid().as_raw()
            && m.nlink() == 1
            && m.mode() & 0o7777 == 0o600
            && m.len() <= 4096,
    )?;
    let mut s = String::new();
    File::open(path)?.take(4097).read_to_string(&mut s)?;
    check(s.len() == m.len() as usize)?;
    Ok(s)
}

fn read_package(dir: &Path, hash: &Value) -> Result<(String, Files)> {
    let pin = repository::directory(dir)?;
    check(
        dir.symlink_metadata()?.mode() & 0o7777 == 0o700
            && fs::read_dir(dir)?
                .take(3)
                .collect::<std::io::Result<Vec<_>>>()?
                .len()
                == 2,
    )?;
    let files = Files::from([
        (SOURCE.into(), read_file(&dir.join(SOURCE))?),
        (TESTS.into(), read_file(&dir.join(TESTS))?),
    ]);
    check(*hash == digest(json!(files).to_string().as_bytes()))?;
    Ok((pin, files))
}

// A tracked package may be edited but staged changes must remain untouched.
fn check_index(checkout: &Path, path: &str, commit: &str) -> Result<()> {
    if commit == "unborn" {
        return Ok(());
    }
    let staged = repository::output(
        checkout,
        &["ls-files", "--stage", "-z", "--", path],
        Some(1024),
    )?;
    let tree = repository::output(
        checkout,
        &[
            "--no-replace-objects",
            "ls-tree",
            "-r",
            "-z",
            commit,
            "--",
            path,
        ],
        Some(1024),
    )?;
    if tree.is_empty() {
        return check(staged.is_empty());
    }
    let mut expected = String::new();
    let mut entries = tree.split_terminator('\0');
    for name in [SOURCE, TESTS] {
        let (oid, file) = entries
            .next()
            .and_then(|s| s.strip_prefix("100644 blob "))
            .and_then(|s| s.split_once('\t'))
            .ok_or("tree")?;
        check(file == format!("{path}/{name}"))?;
        expected.push_str(&format!("100644 {oid} 0\t{file}\0"));
    }
    check(entries.next().is_none() && staged == expected)
}

struct Revision {
    plan: Plan,
    before: Files,
    pin: String,
    regression: usize,
    prompt: Option<String>,
    numeric: bool,
}

fn prepare(
    db: &Connection,
    id: &str,
    checkout: &Path,
    change: &str,
    previous: &str,
    ai: bool,
) -> Result<Revision> {
    let (path, (_, prior)) = latest(db, id)?
        .into_iter()
        .find(|(_, (key, _))| key == previous)
        .ok_or("stale")?;
    let (pin, before) = read_package(&checkout.join(&path), &prior["files_sha256"])?;
    if let Some(installed) = prior.get("installed") {
        check(installed == &pin)?;
    }
    let (mut p, prompt, numeric) = if ai {
        let (p, s, n) = proposal::request(db, id, change, checkout)?;
        (p, Some(s), n)
    } else {
        let p = plan(db, id, change, checkout)?;
        let n = p.code.pairs[0].0.is_i64();
        (p, None, n)
    };
    check_index(checkout, &path, &p.base.1)?;
    // Parse only the literal case data from the exact prior suite. Rebuild
    // every line of executable test code from the trusted template.
    let line = before[TESTS]
        .lines()
        .find_map(|l| l.strip_prefix("cases = "))
        .ok_or("suite")?;
    let mut pairs: Vec<(Value, Value)> = serde_json::from_str(line)?;
    let regression = pairs.len();
    check(
        prior["passed"] == regression
            && regression >= 2
            && pairs.iter().all(|(x, y)| {
                if numeric {
                    x.is_i64() && y.is_i64()
                } else {
                    x.is_string() && y.is_string()
                }
            })
            && rules::suite(String::new(), pairs.clone(), regression)?.files[TESTS]
                == before[TESTS],
    )?;
    pairs.append(&mut p.code.pairs);
    check(pairs.len() <= 96)?;
    let body = p.code.files.remove(SOURCE).unwrap_or_default();
    let mut code = rules::suite(body, pairs, p.code.examples)?;
    code.boundary = p.code.boundary;
    if ai {
        code.files.remove(SOURCE);
    }
    check(code.files[TESTS].len() + code.files.get(SOURCE).map_or(512, String::len) + 1 <= 4096)?;
    p.target = digest(&serde_json::to_vec(&(
        "edit-v1",
        id,
        change,
        &p.target,
        previous,
        &prior,
        &pin,
        &path,
        &code.files,
        ai,
    ))?);
    p.package = path;
    p.code = code;
    Ok(Revision {
        plan: p,
        before,
        pin,
        regression,
        prompt,
        numeric,
    })
}

pub(crate) fn preview(
    db: &Connection,
    id: &str,
    change: &str,
    checkout: &Path,
    previous: &str,
    ai: bool,
) -> Result<Value> {
    let edit = prepare(db, id, checkout, change, previous, ai)?;
    let p = &edit.plan;
    let session = super::super::super::dialog::describe(db, id)?;
    let k = task(id, change, &p.target);
    Ok(
        json!({"target":p.target,"epoch":workspace::trash_revision(db,id)?,"path":p.package,
       "revision":p.revision,"commit":p.base.1,"before":edit.before[SOURCE],"files":p.code.files,
       "regression":edit.regression,"examples":p.code.examples,"boundary":p.code.boundary,"prompt":edit.prompt,
       "existing":db.query_row("SELECT EXISTS(SELECT 1 FROM workspace_job WHERE project=? AND token=?)",params![id,k],|r|r.get::<_,bool>(0))?.then_some(k),
       "grant":if ai && session["phase"]=="ready"{session["grant"].clone()}else{Value::Null}}),
    )
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    id: &str,
    change: String,
    previous: String,
    target: String,
    epoch: i64,
    grant: Option<String>,
) -> Result<Value> {
    let k = task(id, &change, &target);
    check(workspace::trash_revision(db, id)? == epoch)?;
    let ai = grant.is_some();
    let job = Job::Edit {
        change: change.clone(),
        previous: previous.clone(),
        target: target.clone(),
        epoch,
        ai,
    };
    if let Some(raw)=db.query_row("SELECT job FROM assignment JOIN workspace_job USING(project,token) WHERE project=? AND token=?",params![id,k],|r|r.get::<_,String>(0)).optional()?{
        check(serde_json::from_str::<Job>(&raw)?==job)?;
        return execution::apply(db,root,id,&k,execution::Action::Status{})
    }
    let review = preview(
        db,
        id,
        &change,
        &root.join(id).join("checkout"),
        &previous,
        ai,
    )?;
    check(review["target"] == target && execution::room(db)?)?;
    space(root)?;
    if let Some(grant) = grant {
        check(review["grant"] == grant)?;
        proposal::enqueue(
            db,
            root,
            id,
            grant,
            k,
            job,
            review["prompt"].as_str().ok_or("prompt")?.to_owned(),
        )
    } else {
        execution::submit(db, root, id, &k, job, true)
    }
}

pub(crate) fn verify(db: &Connection, id: &str, checkout: &Path, k: &str) -> Result<Value> {
    let (path, (_, saved)) = latest(db, id)?
        .into_iter()
        .find(|(_, (key, _))| key == k)
        .ok_or("stale")?;
    check(saved["commit"] == repository::base(checkout)?.1)?;
    let (pin, files) = read_package(&checkout.join(&path), &saved["files_sha256"])?;
    check(saved["installed"] == pin)?;
    Ok(json!({"path":path,"files":files}))
}

// Retire only the two displaced, pinned files. A restart can finish an
// interrupted cleanup without deleting unrelated data or rerunning tests.
fn retire(stage: &Path, saved: &Value) -> Result<()> {
    if artifacts::missing(stage)? {
        return Ok(());
    }
    check(saved["old_pin"] == repository::directory(stage)?)?;
    for name in [SOURCE, TESTS] {
        let file = stage.join(name);
        if !artifacts::missing(&file)? {
            check(saved[name] == digest(read_file(&file)?.as_bytes()))?;
            fs::remove_file(file)?;
        }
    }
    fs::remove_dir(stage)?;
    Ok(())
}

pub(super) fn run(
    db: &mut Connection,
    root: &Path,
    id: &str,
    k: &str,
    job: &Job,
    prior: Option<&str>,
) -> Result<String> {
    let Job::Edit {
        change,
        previous,
        target,
        ai,
        ..
    } = job
    else {
        return Err("job".into());
    };
    let checkout = root.join(id).join("checkout");
    let stage = root.join(format!(".edit-{k}"));
    let saved: Value = if let Some(prior) = prior {
        serde_json::from_str(prior)?
    } else {
        let mut edit = prepare(db, id, &checkout, change, previous, *ai)?;
        let p = &mut edit.plan;
        check(*target == p.target && artifacts::missing(&stage)?)?;
        if let Some(prompt) = edit.prompt {
            proposal::fill(db, id, k, &prompt, edit.numeric, p)?;
        }
        let mut report = report(p);
        report["regression"] = json!(edit.regression);
        report["reference"] = json!(p.base.0);
        report["before_sha256"] = json!(digest(json!(edit.before).to_string().as_bytes()));
        let failed = p.code.test()?;
        open(db, id)?;
        check(
            prepare(db, id, &checkout, change, previous, *ai)?
                .plan
                .target
                == *target,
        )?;
        if let Some(index) = failed {
            report["failed_case"] = json!(index);
            report["rolled_back"] = json!(true);
            return Ok(report.to_string());
        }
        report["passed"] = json!(p.code.pairs.len());
        mkdir(&stage)?;
        artifacts::write_files(&stage, &p.code.files)?;
        report["installed"] = json!(read_package(&stage, &report["files_sha256"])?.0);
        File::open(&stage)?.sync_all()?;
        File::open(root)?.sync_all()?;
        let saved = json!({"report":report,"old_pin":edit.pin,"target":target,
            "__init__.py":digest(edit.before[SOURCE].as_bytes()),"tests.py":digest(edit.before[TESTS].as_bytes())});
        let tx = db.transaction()?;
        check(tx.execute("UPDATE assignment SET evidence=? WHERE project=? AND token=? AND state='running' AND evidence='unconfirmed'",
            params![saved.to_string(),id,k])?==1)?;
        history::commit(tx)?;
        saved
    };
    let report = &saved["report"];
    let (path, (_, old)) = latest(db, id)?
        .into_iter()
        .find(|(_, (key, _))| key == previous)
        .ok_or("stale")?;
    let destination = checkout.join(&path);
    check(
        saved["target"] == *target
            && report["path"] == path
            && report["before_sha256"] == old["files_sha256"],
    )?;
    let base = repository::base(&checkout)?;
    check(report["commit"] == base.1)?;
    check(report["reference"] == base.0)?;
    check_index(&checkout, &path, &base.1)?;
    if report["installed"] != repository::directory(&destination)? {
        let mut current = prepare(db, id, &checkout, change, previous, *ai)?;
        check(current.plan.target == *target && saved["old_pin"] == current.pin)?;
        if let Some(prompt) = current.prompt {
            proposal::fill(db, id, k, &prompt, current.numeric, &mut current.plan)?;
        }
        let (pin, files) = read_package(&stage, &report["files_sha256"])?;
        check(report["installed"] == pin && files == current.plan.code.files)?;
        space(root)?;
        renameat_with(CWD, &stage, CWD, &destination, RenameFlags::EXCHANGE)?;
    }
    check(report["installed"] == read_package(&destination, &report["files_sha256"])?.0)?;
    File::open(&checkout)?.sync_all()?;
    File::open(root)?.sync_all()?;
    retire(&stage, &saved)?;
    File::open(root)?.sync_all()?;
    Ok(report.to_string())
}
