//! One bounded local recipe. Neither project files nor conversation strings
//! can supply executable bytes, paths, environment, or a provider request.
use super::{
    artifacts, check, digest, git, history, log, now, open, record, repository, space, workspace,
    Result,
};
use crate::work::assisted::clarification::{assignment, Assignment};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const DIR: &str = "expense-tracker";
const STEPS: [&str; 5] = [
    "Record expenses with positive amounts, calendar dates and optional descriptions",
    "Offer starter categories and remember custom categories",
    "Show monthly totals and a breakdown by category",
    "Keep expenses in one browser profile on this origin",
    "Run automated checks for entry, categories, totals and persistence",
];
const LEDGER: &str = include_str!("ledger/ledger.js");
const UI: &str = include_str!("ledger/ui.js");
const SUITE: &str = include_str!("ledger/tests.js");

// This is a suggestion for a fixed build, never an interpretation of arbitrary
// text as authority. The owner sees the exact scope before assigning it.
pub(super) fn matches_plan(a: &Assignment) -> bool {
    let objective = a.objective.to_ascii_lowercase();
    if !objective.contains("expense") || a.actions.len() != STEPS.len() || a.decisions.len() != 2 {
        return false;
    }
    type Group = (
        &'static [&'static str],
        &'static [&'static str],
        &'static [usize],
    );
    let group: &[Group] = &[
        (&["expense", "entry"], &["amount", "date"], &[]),
        (&["categor"], &["categor", "expense"], &[1]),
        (&["month", "total"], &["month", "total"], &[1, 2]),
        (&["local", "stor"], &["categor", "expense"], &[1, 2]),
        (&["automat"], &["suite"], &[1, 2, 3, 4]),
    ];
    for ((action, check, deps), (needs, evidence, requires)) in a.actions.iter().zip(group) {
        let action = action.to_ascii_lowercase();
        let check = check.to_ascii_lowercase();
        if [
            "cloud",
            "shared",
            "sync",
            "export",
            "encrypt",
            "remote database",
            "upload",
            "deploy",
            "import",
            "income",
            "refund",
            "bank",
            "exchange rate",
            "do not",
            "instead",
        ]
        .iter()
        .any(|word| action.contains(word) || check.contains(word))
            || !needs.iter().all(|s| action.contains(s))
            || !evidence.iter().all(|s| check.contains(s))
            || !requires.iter().all(|i| deps.contains(i))
        {
            return false;
        }
    }
    let answer = |word: &str| {
        a.decisions
            .iter()
            .find(|(q, _)| q.to_ascii_lowercase().contains(word))
            .map(|(_, r)| r.trim().trim_end_matches('.').to_ascii_lowercase())
            .unwrap_or_default()
    };
    let web = answer("web");
    let categories = answer("categor");
    let terms = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric()).any(|v| {
            matches!(
                v,
                "no" | "never"
                    | "not"
                    | "instead"
                    | "except"
                    | "avoid"
                    | "without"
                    | "only"
                    | "cloud"
                    | "desktop"
                    | "mobile"
                    | "shared"
                    | "sync"
                    | "server"
            )
        })
    };
    !terms(&web)
        && !terms(&categories)
        && (web == "web" || web.contains("web app") || web.contains("browser"))
        && (categories == "both"
            || ((categories.contains("starter")
                || categories.contains("list")
                || categories.contains("predefined"))
                && (categories.contains("add my own")
                    || categories.contains("custom")
                    || categories.contains("user-defined"))))
}

fn package(a: &Assignment) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for (file, content) in [
        ("index.html", include_str!("ledger/index.html")),
        ("style.css", include_str!("ledger/style.css")),
        ("ledger.js", LEDGER),
        ("ui.js", UI),
        ("tests.js", SUITE),
        ("README.md", include_str!("ledger/README.md")),
    ] {
        files.insert(format!("{DIR}/{file}"), content.to_owned());
    }
    let mut spec = String::from(
        "# Expense ledger\n\n## Purpose\n\nRecord expenses in a private browser profile and summarize spending by category and calendar month.\n\n## Requirements\n",
    );
    for (i, ((_, _, after), step)) in a.actions.iter().zip(STEPS).enumerate() {
        let n = i + 1;
        let (given, expected) = [
            (
                "a valid entry is saved",
                "it appears in the list and invalid dates and amounts are rejected",
            ),
            (
                "a new category is used",
                "it appears alongside the starter categories",
            ),
            (
                "a month is selected",
                "totals include only entries in the selected month",
            ),
            (
                "the ledger is reopened",
                "saved entries and custom categories are available offline",
            ),
            (
                "the suite runs",
                "a failed check returns a nonzero exit status",
            ),
        ][i];
        spec.push_str(&format!("\n### Requirement: Task {n}\nThe application SHALL {}.\n\nPrerequisites {after:?}\n\n#### Scenario: Check {n}\n- **WHEN** {given}\n- **THEN** {expected}\n",step.to_lowercase()));
    }
    files.insert(format!("{DIR}/openspec/specs/ledger/spec.md"), spec);
    files
}

struct Build {
    path: PathBuf,
    base: (String, String),
    task: String,
    review: String,
    files: BTreeMap<String, String>,
}
fn resolve(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    a: &Assignment,
) -> Result<Build> {
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    check(matches_plan(a))?;
    let path = root.join(id).join("checkout");
    let bound: String = db.query_row("SELECT checkout FROM project WHERE id=?", [id], |r| {
        r.get(0)
    })?;
    check(path == Path::new(&bound))?;
    git::inspect(&path)?;
    let base = repository::base(&path)?;
    check(artifacts::missing(&path.join(DIR))?)?;
    repository::untracked(&path, DIR, DIR)?;
    let files = package(a);
    let task = digest(&serde_json::to_vec(&(
        "application-v1",
        anchor,
        id,
        source,
        &a.fingerprint,
        &base,
        workspace::trash_revision(db, id)?,
        &files,
    ))?);
    let review = digest(&serde_json::to_vec(&(&task, &a.review))?);
    Ok(Build {
        path,
        base,
        task,
        review,
        files,
    })
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    saved: &str,
    target: Option<String>,
) -> Result<Value> {
    check(workspace::exists(db, "commit_job")?)?;
    let a = assignment(db, id, source)?;
    check(a.saved == saved)?;
    if super::task_execution::relevant(&a) {
        return super::task_execution::assign(db, root, anchor, id, source, &a, target);
    }
    let change = format!("application:{source}");
    if let Some((task, state, oid)) = db
        .query_row(
            "SELECT task,state,oid FROM commit_job WHERE project=? AND change_key=?",
            params![id, change],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?
    {
        return Ok(json!({"state":state,"task":task,"commit":oid}));
    }
    if !matches_plan(&a) {
        check(target.is_none())?;
        if super::records::documents::eligible(&a) {
            return super::records::assign(db, root, anchor, id, source, saved, None);
        }
        return Ok(json!({"state":"unsupported","authorized_requests":0}));
    }
    let b = resolve(db, root, anchor, id, source, &a)?;
    let Some(target) = target else {
        return Ok(json!({"state":"preview","steps":STEPS,"target":b.review,
            "branch":format!("atomos-{}",b.task),"base":b.base.1,"authorized_requests":0}));
    };
    check(target == b.review)?;
    space(root)?;
    let tx = db.transaction()?;
    check(tx.query_row(
        "SELECT count(*)<128 FROM commit_job WHERE project=?",
        [id],
        |r| r.get(0),
    )?)?;
    tx.execute(
        "INSERT INTO commit_job(task,project,change_key,state,created) VALUES(?,?,?,'queued',?)",
        params![b.task, id, change, now()?],
    )?;
    log(&tx,id,&b.task,"owner","Build the five saved expense tracker tasks on a local branch. No provider request, deployment or push.")?;
    history::commit(tx)?;
    Ok(json!({"state":"queued","task":b.task}))
}

// Evaluate only embedded modules, using the same exports as the shipped suite.
// Never search the checkout for scripts, modules, test hooks or dependencies.
fn test(ledger: &str) -> Result<bool> {
    let program = format!(
        r#"
        const modules = new Map([["node:assert/strict", require("node:assert/strict")]]);
        function load(name, init) {{
            const m = {{}};
            init(m, key => modules.get(key));
            modules.set(name, m.exports);
        }}
        load("./ledger.js", (module,require)=>{{ {ledger}
        }});
        load("./ui.js", (module,require)=>{{ {UI}
        }});
        load("./tests.js", (module,require)=>{{ {SUITE}
        }});
    "#
    );
    run_node(&program, None)
}

pub(super) fn run_node(program: &str, data: Option<&str>) -> Result<bool> {
    use std::io::Write;
    check(program.len() <= 16384 && data.map_or(0, str::len) <= 3500)?;
    let mut child = Command::new("/usr/bin/node")
        .env_clear()
        .current_dir("/")
        .args([
            "--jitless",
            "--v8-pool-size=1",
            "--no-addons",
            "--max-old-space-size=32",
            "-e",
            program,
        ])
        .stdin(if data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Keep the private design out of process listings. It fits in one pipe write.
    if let Some(data) = data {
        if let Err(e) = child
            .stdin
            .take()
            .ok_or("missing input")?
            .write_all(data.as_bytes())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.into());
        }
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("suite unavailable".into());
            }
        }
    }
}

pub(super) fn run(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    source: i64,
    published: &mut bool,
) -> Result<()> {
    let (state, created): (String, i64) = db.query_row(
        "SELECT state,created FROM commit_job WHERE task=? AND project=?
        AND answer IS NULL AND prompt IS NULL",
        params![task, id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(matches!(state.as_str(), "queued" | "publishing"))?;
    let current = |db: &Connection| -> Result<Build> {
        let a = assignment(db, id, source)?;
        let b = resolve(db, root, anchor, id, source, &a)?;
        check(b.task == task)?;
        Ok(b)
    };
    space(root)?;
    current(db)?;
    if !test(LEDGER)? {
        check(state == "queued")?;
        return record(
            db,
            id,
            task,
            "failed",
            "Local application tests failed. No branch created.",
        );
    }
    if state == "queued" {
        let tx = db.transaction()?;
        for (i, step) in STEPS.iter().enumerate() {
            log(
                &tx,
                id,
                task,
                "instance",
                &format!("Local check {} passed. {step}.", i + 1),
            )?;
        }
        tx.execute(
            "UPDATE commit_job SET state='publishing' WHERE task=?",
            [task],
        )?;
        history::commit(tx)?;
    }
    let b = current(db)?;
    let oid = git::publish(&b.path, &b.base, task, created, b.files)?;
    *published = true;
    // Replaying after a receipt failure can only adopt the identical branch.
    let tx = db.transaction()?;
    tx.execute(
        "UPDATE commit_job SET state='committed',oid=? WHERE task=?",
        params![oid, task],
    )?;
    log(&tx,id,task,"instance",&format!("Built and tested all five tasks locally. Open expense-tracker/README.md on atomos-{task}.\nCommit {oid}\nNo Codex request, deployment or push."))?;
    history::commit(tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_a_broken_month_filter() {
        assert!(test(LEDGER).unwrap());
        let broken = LEDGER.replace("e.date.slice(0,7) === period", "true");
        assert_ne!(broken, LEDGER);
        assert!(!test(&broken).unwrap());
    }
}
