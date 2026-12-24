//! A revision is a new local job, never a replay of an earlier grant.
//! Its input is the last intact owner turn and the last checked Git package.
use super::*;
use crate::work::assisted::worker::{serial, Action};

type Files = BTreeMap<String, String>;
const MAIN: &str = "program/main.py";
const HELPER: &str = "program/helper.py";
const CASES: &str = "program/examples.json";

// Each row belongs to one feedback turn. While sending, answer binds the
// account serial and simulation mode. A settled candidate replaces it and a
// successful commit retains only the file manifest and predecessor in prompt.
fn latest(db: &Connection, id: &str) -> Result<(String, String)> {
    Ok(db.query_row("SELECT task,state FROM commit_job WHERE project=? AND change_key GLOB 'update:*' ORDER BY rowid DESC LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?)))?)
}

fn parent(db: &Connection, id: &str) -> Result<(String, String)> {
    Ok(db.query_row("SELECT task,oid FROM commit_job WHERE project=? AND state='committed' AND (change_key GLOB 'utility:*' OR change_key GLOB 'update:*') ORDER BY rowid DESC LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?)))?)
}

struct Source {
    key: String,
    pos: i64,
    repo: PathBuf,
    prior: String,
    oid: String,
    feedback: String,
}
// The original build and owner note must still be current. The only allowed
// subsequent turns are our assignment, local review offer and provider reply.
fn source(db: &Connection, root: &Path, anchor: &str, id: &str, offset: i64) -> Result<Source> {
    let (prior, oid) = parent(db, id)?;
    let (pos, feedback): (i64, String) = db.query_row(
        "SELECT m.position,m.body FROM planning_turn t JOIN message_event m USING(project,position)
 WHERE t.project=?1 AND m.position=(SELECT max(position) FROM history WHERE project=?1)-?2
 AND m.revision=1 AND m.target=m.position AND m.body IS NOT NULL
 AND m.position>(SELECT max(position) FROM commit_event WHERE project=?1 AND task=?3)",
        params![id, offset, prior],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(!feedback.trim().is_empty() && feedback.len() <= 2048)?;
    let (repo, _, key) = binding(
        db,
        root,
        anchor,
        id,
        pos,
        &feedback,
        Some(&format!("revision-v1:{prior}:{oid}")),
        true,
    )?;
    Ok(Source {
        key,
        pos,
        repo,
        prior,
        oid,
        feedback,
    })
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    target: &str,
) -> Result<Value> {
    let s = source(db, root, anchor, id, 0)?;
    check(s.key == target && serial(db)?.is_some())?;
    let tx = db.transaction()?;
    check(tx.query_row("SELECT count(*)<128 AND count(*) FILTER (WHERE state IN ('checking','sending','queued','claimed','publishing','candidate','interrupted','rehearsing','revision_pending','collection_pending'))=0 FROM commit_job WHERE project=?",[id],|r|r.get::<_,bool>(0))?)?;
    tx.execute("UPDATE commit_job SET state='superseded' WHERE project=? AND change_key GLOB 'update:*' AND state='review'",[id])?;
    tx.execute(
        "INSERT INTO commit_job(task,project,change_key,state,created) VALUES(?,?,?,'checking',?)",
        params![target, id, format!("update:{}", s.pos), now()?],
    )?;
    log(&tx,id,target,"instance","Checking your change against the last tested program. The original stays available. No Codex request.")?;
    history::commit(tx)?;
    Ok(json!({"state":"checking"}))
}

fn code(files: &Files) -> Result<Code> {
    let code = Code {
        main: files.get(MAIN).ok_or("main")?.clone(),
        helper: files.get(HELPER).ok_or("helper")?.clone(),
    };
    validate(&code)?;
    Ok(code)
}
fn load(db: &Connection, root: &Path, anchor: &str, id: &str, s: &Source) -> Result<Files> {
    utility::delivery(db, root, anchor, id, &s.oid)?.ok_or_else(|| "missing parent".into())
}
fn request(s: &Source, files: &Files) -> Result<String> {
    let text=prompt(&format!("Revise this tested implementation. Keep prior behavior except for the requested change. Include a new example demonstrating the change. All saved checks will run again.\nChange: {}\nPrevious generated source: {}",s.feedback,serde_json::to_string(&code(files)?)?));
    check(text.len() <= 2048)?;
    Ok(text)
}

pub(super) fn delivery(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
) -> Result<Option<Files>> {
    let row=db.query_row("SELECT task,answer FROM commit_job WHERE project=? AND oid=? AND state='committed' AND change_key GLOB 'update:*'",params![id,oid],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
    let Some((task, raw)) = row else {
        return Ok(None);
    };
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    let repo = root.join(id).join("checkout");
    git::inspect(&repo)?;
    check(
        oid.len() == 40
            && oid.bytes().all(|b| b.is_ascii_hexdigit())
            && repository::output(
                &repo,
                &[
                    "show-ref",
                    "--verify",
                    "--hash",
                    &format!("refs/heads/atomos-{task}"),
                ],
                Some(128),
            )?
            .trim()
                == oid,
    )?;
    let mut manifest: Files = serde_json::from_str(&raw)?;
    check((5..=18).contains(&manifest.len()))?;
    for (path, hash) in &mut manifest {
        let body = repository::output(
            &repo,
            &[
                "--no-replace-objects",
                "cat-file",
                "blob",
                &format!("{oid}:{path}"),
            ],
            Some(65536),
        )?;
        check(digest(body.as_bytes()) == *hash)?;
        *hash = body;
    }
    Ok(Some(manifest))
}

pub(crate) fn pending(db: &Connection, id: &str) -> Result<bool> {
    Ok(workspace::exists(db, "commit_job")?
        && matches!(
            latest(db, id).map(|(_, v)| v).as_deref(),
            Ok("review" | "sending")
        ))
}

pub(super) fn offer(db: &Connection, root: &Path, anchor: &str, id: &str) -> Result<Value> {
    let (task, state) = latest(db, id)?;
    let s = source(db, root, anchor, id, 2)?;
    check(state == "review" && s.key == task && serial(db)?.is_some())?;
    let text = request(&s, &load(db, root, anchor, id, &s)?)?;
    Ok(json!({"task":task,"prompt":text}))
}

pub(super) fn annotate(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    progress: &mut Value,
) -> Result<()> {
    let (current, oid) = parent(db, id)?;
    let previous:Option<String>=db.query_row(
        "SELECT prompt FROM commit_job WHERE project=? AND task=? AND change_key GLOB 'update:*'",
        params![id,current],|r|r.get(0)
    ).optional()?;
    if let Some(prior) = previous {
        progress["prior_files"] = json!({"commit":prior});
    }
    progress["utility_files"] = json!({"commit":oid});
    if let Ok((task, state)) = latest(db, id) {
        progress["update_state"] = json!(state);
        if state == "checking" || state == "sending" {
            return Ok(());
        }
        if state == "review"
            && serial(db)?.is_some()
            && source(db, root, anchor, id, 2).is_ok_and(|s| s.key == task)
        {
            progress["update_task"] = json!(task);
        }
    }
    if let Ok(s) = source(db, root, anchor, id, 0) {
        progress["update_target"] = json!(s.key);
    }
    Ok(())
}

pub(in crate::work) fn control(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    action: Action,
) -> Result<Value> {
    let (task, state) = latest(db, id)?;
    let tx = db.transaction()?;
    let matches_grant = |key: &str, simulated: bool| -> Result<i64> {
        check(state == "sending" && key == task)?;
        let raw: String = tx.query_row(
            "SELECT answer FROM commit_job WHERE project=? AND task=? AND state='sending'",
            params![id, task],
            |r| r.get(0),
        )?;
        let (grant, mode): (i64, bool) = serde_json::from_str(&raw)?;
        check(mode == simulated)?;
        Ok(grant)
    };
    let change = |next: &str, answer: Option<&str>| -> Result<()> {
        check(
            tx.execute(
                "UPDATE commit_job SET state=?,answer=? WHERE project=? AND task=? AND state=?",
                params![next, answer, id, task, state],
            )? == 1,
        )
    };
    if let Action::Settle {
        task: key,
        simulated,
        outcome,
        text: None,
        input: None,
        output: None,
    } = &action
    {
        matches_grant(key, *simulated)?;
        check(matches!(outcome.as_str(), "paused" | "unknown"))?;
        change(outcome, None)?;
        log(
            &tx,
            id,
            &task,
            "instance",
            &format!("Revision outcome {outcome}. No retry. Previous program retained."),
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":outcome}));
    }
    let s = source(&tx, root, anchor, id, 2)?;
    check(s.key == task)?;
    let prompt = request(&s, &load(&tx, root, anchor, id, &s)?)?;
    let serial = serial(&tx)?.ok_or("busy")?;
    let scope = json!({"project":id,"task":task,"prompt":prompt,"serial":serial});
    match action {
        Action::Disclosure { task: key } => check(state == "review" && key == task)?,
        Action::Authorize {
            task: key,
            serial: expected,
            simulated,
        } => {
            check(state == "review" && key == task && serial == expected)?;
            change(
                "sending",
                Some(&serde_json::to_string(&(serial, simulated))?),
            )?;
            history::commit(tx)?;
        }
        Action::Recheck {
            task: key,
            serial: expected,
            simulated,
        } => check(matches_grant(&key, simulated)? == serial && serial == expected)?,
        Action::Settle {
            task: key,
            simulated,
            outcome,
            text,
            input,
            output,
        } => {
            check(matches_grant(&key, simulated)? == serial && outcome == "answered")?;
            let raw = text.ok_or("answer")?;
            let i = input.ok_or("input")?;
            let o = output.ok_or("output")?;
            check((1..=922000).contains(&i) && (1..=128000).contains(&o))?;
            let (next, summary) = if let Ok(p) = prepared(&raw, true) {
                change("checking", Some(&raw))?;
                ("checking", p.summary)
            } else {
                change("invalid", None)?;
                (
                    "invalid",
                    "Invalid response. Previous program retained.".to_string(),
                )
            };
            log(
                &tx,
                id,
                &task,
                if simulated { "codex" } else { "codex_live" },
                &format!(
                    "Unverified revision. {summary}\nReported usage {i} input and {o} output."
                ),
            )?;
            history::commit(tx)?;
            return Ok(json!({"state":next}));
        }
        Action::Next => return Err("private revision".into()),
    }
    Ok(scope)
}

// Only a complete example can authorize a deterministic comparison change.
// Arbitrary prose never becomes executable code or an inferred test.
fn example(text: &str) -> Option<(Value, Value)> {
    let text = text.trim().strip_suffix('.').unwrap_or(text.trim());
    let (left, right) = text
        .strip_prefix("For ")
        .or_else(|| text.strip_prefix("for "))?
        .split_once(", return ")?;
    Some((
        serde_json::from_str(left).ok()?,
        serde_json::from_str(right).ok()?,
    ))
}

enum ResultOfCheck {
    Stop(&'static str, &'static str),
    Ready(Files, usize),
}
fn revise(s: &Source, files: &Files, answer: Option<&str>) -> Result<ResultOfCheck> {
    use repair::Outcome;
    use ResultOfCheck::*;
    let mut p = Package {
        code: code(files)?,
        cases: serde_json::from_str(files.get(CASES).ok_or("cases")?)?,
        summary: String::new(),
    };
    let failed = Stop("failed", "A saved check failed or could not run.");
    if !matches!(repair::test(&mut p, "", false).1, Outcome::Passed) {
        return Ok(failed);
    }
    if p.cases.len() >= 32 {
        return Ok(Stop(
            "blocked",
            "The program has reached the limit of 32 examples.",
        ));
    }
    let review = || {
        if !utility::supported_change(&s.feedback) {
            return Stop(
                "blocked",
                "This program supports local JSON calculations only.",
            );
        }
        if request(s, files).is_ok() {
            Stop("review","I need help with this change. Choose Review revision to see what Codex would receive. Nothing has been sent.")
        } else {
            Stop(
                "blocked",
                "This change and source exceed the private review limit.",
            )
        }
    };
    if let Some(case) = example(&s.feedback) {
        if p.cases.iter().any(|(x, y)| *x == case.0 && *y != case.1) {
            return Ok(Stop(
                "failed",
                "The requested result conflicts with an existing check.",
            ));
        }
        check(case.1.to_string().len() <= 768)?;
        p.cases.push(case);
    } else if answer.is_none() {
        return Ok(review());
    }
    if let Some(raw) = answer {
        let candidate = prepared(raw, true)?;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut evidence = false;
        for (x, y) in candidate.cases {
            if let Some((_, want)) = p.cases.iter().find(|(v, _)| v == &x) {
                if *want != y {
                    return Ok(Stop(
                        "failed",
                        "The proposal conflicts with a saved example.",
                    ));
                }
            } else {
                evidence |= execute(&p.code, &x, deadline)? != y;
                p.cases.push((x, y));
            }
        }
        if !evidence && example(&s.feedback).is_none() {
            return Ok(Stop("failed", "No example demonstrated a changed result."));
        }
        p.code = candidate.code;
    } else {
        match repair::test(&mut p, "", true).1 {
            Outcome::Passed => {
                return Ok(Stop(
                    "unchanged",
                    "The current program already passes this example.",
                ))
            }
            Outcome::Fixed(_) => (),
            Outcome::Review(_) => return Ok(review()),
            Outcome::Stop(why) => return Ok(Stop("failed", why)),
        }
    }
    if p.cases.len() > 32 {
        return Ok(Stop(
            "blocked",
            "The revision exceeds the limit of 32 examples.",
        ));
    }
    if !matches!(repair::test(&mut p, "", false).1, Outcome::Passed) {
        return Ok(failed);
    }
    check(p.code.main != files[MAIN] || p.code.helper != files[HELPER])?;
    let mut next = files.clone();
    next.insert(MAIN.into(), p.code.main);
    next.insert(HELPER.into(), p.code.helper);
    next.insert(CASES.into(), serde_json::to_string_pretty(&p.cases)?);
    let spec = "program/openspec/specs/application/spec.md";
    let path = if next.contains_key(spec) {
        spec
    } else {
        "program/openspec/specs/task-1/spec.md"
    };
    let note = s
        .feedback
        .lines()
        .map(|l| format!("    {l}\n"))
        .collect::<String>();
    next.get_mut(path).ok_or("spec")?.push_str(&format!("\n### Requirement: Revision {}\nThe program SHALL satisfy the following additional request.\n\n{note}\n#### Scenario: Retained behavior\n- **WHEN** all saved inputs are run\n- **THEN** each output matches its expected value\n",s.pos));
    if let Some(doc) = next.get_mut("README.md") {
        doc.push_str(&format!(
            "\nRevision {} passed {} local examples. [Updated requirements]({path})\n",
            s.pos,
            p.cases.len()
        ));
    }
    check(next.values().all(|text| text.len() <= 32768))?;
    Ok(Ready(next, p.cases.len()))
}

fn job(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    key: &str,
) -> Result<(Source, Files, Option<String>, i64)> {
    let (raw,date):(Option<String>,i64)=db.query_row("SELECT answer,created FROM commit_job WHERE project=? AND task=? AND state='checking' AND change_key GLOB 'update:*'",params![id,key],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let s = source(db, root, anchor, id, if raw.is_some() { 3 } else { 1 })?;
    check(s.key == key && latest(db, id)?.0 == key && crate::work::enabled(db, anchor)?)?;
    space(root)?;
    let files = load(db, root, anchor, id, &s)?;
    Ok((s, files, raw, date))
}

fn run(anchor: &str, id: &str, key: &str) -> Result<()> {
    let (s, files, raw, date) = {
        let (_lock, root, db, ready) = crate::acquire(false, false, true)?;
        check(ready)?;
        job(&db, &root, anchor, id, key)?
    };
    let outcome = revise(&s, &files, raw.as_deref())?;
    let (_lock, root, mut db, ready) = crate::acquire(false, false, true)?;
    check(ready)?;
    let (current, original, reply, created) = job(&db, &root, anchor, id, key)?;
    check(original == files && reply == raw && date == created)?;
    let tx = db.transaction()?;
    let message = match outcome {
        ResultOfCheck::Stop(state, why) => {
            check(
                tx.execute(
                    "UPDATE commit_job SET state=?,answer=NULL WHERE task=? AND state='checking'",
                    params![state, key],
                )? == 1,
            )?;
            format!("{why} Previous program retained.")
        }
        ResultOfCheck::Ready(next, count) => {
            let hashes: Files = next
                .iter()
                .map(|(k, v)| (k.clone(), digest(v.as_bytes())))
                .collect();
            let changes = next
                .into_iter()
                .filter(|(name, body)| files.get(name) != Some(body))
                .collect();
            let oid = git::revise(
                &current.repo,
                key,
                date,
                changes,
                &current.prior,
                &current.oid,
            )?;
            check(tx.execute("UPDATE commit_job SET state='committed',oid=?,prompt=?,answer=? WHERE task=? AND state='checking'",params![oid,current.oid,serde_json::to_string(&hashes)?,key])?==1)?;
            let route = if raw.is_none() {
                "Locally revised"
            } else {
                "Checked the Codex revision of"
            };
            format!("{route} the program. All {count} examples passed. Saved local commit {}. Previous version retained. No push.",&oid[..12])
        }
    };
    log(&tx, id, key, "instance", &message)?;
    history::commit(tx)?;
    Ok(())
}

pub(super) fn step(anchor: &str, id: &str, key: &str) -> Result<()> {
    if run(anchor, id, key).is_err() {
        let (_lock, _, mut db, ready) = crate::acquire(false, false, true)?;
        check(ready)?;
        let tx = db.transaction()?;
        if tx.execute("UPDATE commit_job SET state='blocked',answer=NULL WHERE project=? AND task=? AND state='checking' AND change_key GLOB 'update:*'",params![id,key])?==1{
 log(&tx,id,key,"instance","Revision stopped. Project state changed or verification was unavailable. Previous program retained. No retry.")?;
 history::commit(tx)?;
 }
    }
    Ok(())
}
