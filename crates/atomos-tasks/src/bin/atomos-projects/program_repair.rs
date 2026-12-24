//! One repair per workspace program. The first proposal and its examples
//! remain immutable. Only a settled, separately scoped correction can requeue it.
use super::*;
use crate::work::assisted::worker::Action;

#[derive(PartialEq)]
pub(super) struct Record {
    original: String,
    failed: usize,
    serial: Option<i64>,
    candidate: Option<String>,
}

pub(super) fn load(db: &Connection, task: &str, raw: &str) -> Result<Option<Record>> {
    if !workspace::exists(db, "program_repair")? {
        return Ok(None);
    }
    let record = db
        .query_row(
            "SELECT original,failed,serial,candidate FROM program_repair WHERE task=?",
            [task],
            |r| {
                Ok(Record {
                    original: r.get(0)?,
                    failed: r.get(1)?,
                    serial: r.get(2)?,
                    candidate: r.get(3)?,
                })
            },
        )
        .optional()?;
    if let Some(r) = &record {
        check(r.original == digest(raw.as_bytes()))?;
    }
    Ok(record)
}

impl Record {
    pub(super) fn save(&self, tx: &Transaction, task: &str) -> Result<()> {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS program_repair(
          task TEXT PRIMARY KEY REFERENCES commit_job(task), original TEXT NOT NULL,
          failed INTEGER NOT NULL, serial INTEGER, candidate TEXT, review_key TEXT UNIQUE) STRICT;",
        )?;
        tx.execute(
            "INSERT INTO program_repair(task,original,failed,serial,candidate) VALUES(?,?,?,?,?)",
            params![
                task,
                self.original,
                self.failed,
                self.serial,
                self.candidate
            ],
        )?;
        Ok(())
    }

    // Neither a local edit nor a second proposal may replace the test oracle.
    pub(super) fn apply(&self, p: &mut Package) -> Result<()> {
        let raw = self.candidate.as_deref().ok_or("unsettled repair")?;
        if self.serial.is_none() {
            p.code = serde_json::from_str(raw)?;
            validate(&p.code)?;
        } else {
            let next = prepared(raw, true)?;
            p.code = next.code;
            p.summary = next.summary;
            for (input, expected) in next.cases {
                if let Some((_, prior)) = p.cases.iter().find(|(x, _)| x == &input) {
                    check(*prior == expected)?;
                } else {
                    p.cases.push((input, expected));
                }
            }
        }
        Ok(())
    }
}

type Cases = [(Value, Value)];
fn consistent(cases: &Cases) -> bool {
    cases
        .iter()
        .enumerate()
        .all(|(i, (x, y))| cases[..i].iter().all(|(a, b)| a != x || b == y))
}

// Only touch whole comparison tokens in simple source. Skip modules with
// strings, comments or continuations rather than guessing Python syntax.
fn edits(code: &Code) -> Result<Vec<Code>> {
    let mut edits = Vec::new();
    for (main, text) in [(true, &code.main), (false, &code.helper)] {
        if !text.is_ascii() || text.contains(['\'', '"', '#', '\\']) {
            continue;
        }
        let mut at = 0;
        while at < text.len() {
            let start = at;
            at += 1;
            if !b"<>!=".contains(&text.as_bytes()[start]) {
                continue;
            }
            while at < text.len() && b"<>!=".contains(&text.as_bytes()[at]) {
                at += 1;
            }
            let replacement = match &text[start..at] {
                "<" => "<=",
                "<=" => "<",
                ">" => ">=",
                ">=" => ">",
                "==" => "!=",
                "!=" => "==",
                _ => continue,
            };
            if edits.len() == 4 {
                return Ok(Vec::new());
            }
            let mut next = Code {
                main: code.main.clone(),
                helper: code.helper.clone(),
            };
            let source = if main {
                &mut next.main
            } else {
                &mut next.helper
            };
            source.replace_range(start..at, replacement);
            validate(&next)?;
            edits.push(next);
        }
    }
    Ok(edits)
}

pub(super) enum Outcome {
    Passed,
    Fixed(Record),
    Review(Record),
    Stop(&'static str),
}

pub(super) fn diagnose(
    p: &mut Package,
    raw: &str,
    failed: usize,
    observed: &Value,
) -> Result<Outcome> {
    if !consistent(&p.cases) {
        return Ok(Outcome::Stop("Checks disagree on the same input."));
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    let (input, expected) = &p.cases[failed];
    if execute(&p.code, input, deadline)? != *observed {
        return Ok(Outcome::Stop("The wrong output did not repeat."));
    }
    // Do not turn an execution error in a later case into a repair grant.
    for (value, _) in &p.cases[failed + 1..] {
        execute(&p.code, value, deadline)?;
    }
    let mut record = Record {
        original: digest(raw.as_bytes()),
        failed,
        serial: None,
        candidate: None,
    };
    let mut winner = None;
    'candidate: for next in edits(&p.code)? {
        if execute(&next, input, deadline)? != *expected {
            continue;
        }
        for (i, (value, want)) in p.cases.iter().enumerate() {
            if i != failed && execute(&next, value, deadline)? != *want {
                continue 'candidate;
            }
        }
        if winner.is_some() {
            return Ok(Outcome::Stop(
                "Several local edits passed. More evidence is needed.",
            ));
        }
        winner = Some(next);
    }
    let Some(code) = winner else {
        return Ok(Outcome::Review(record));
    };
    for (value, want) in &p.cases {
        check(execute(&code, value, deadline)? == *want)?;
    }
    record.candidate = Some(serde_json::to_string(&code)?);
    p.code = code;
    Ok(Outcome::Fixed(record))
}

pub(super) fn test(p: &mut Package, raw: &str, allow: bool) -> (usize, Outcome) {
    let deadline = Instant::now() + Duration::from_secs(4);
    let error = Outcome::Stop("Execution or verification was unavailable.");
    for (i, (input, expected)) in p.cases.iter().enumerate() {
        match execute(&p.code, input, deadline) {
            Ok(actual) if actual == *expected => (),
            Ok(actual) if allow => return (i, diagnose(p, raw, i, &actual).unwrap_or(error)),
            Ok(_) => {
                return (
                    i,
                    Outcome::Stop("The implementation returned a different result."),
                )
            }
            Err(_) => return (i, error),
        }
    }
    (p.cases.len(), Outcome::Passed)
}

pub(crate) fn exists(db: &Connection, id: &str) -> Result<bool> {
    Ok(workspace::exists(db,"commit_job")? && db.query_row(
       "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND change_key GLOB 'utility:*')",
       [id],|r| r.get(0))?)
}

fn correction(request: &str, raw: &str, failed: usize, previous: usize) -> Result<String> {
    let p = prepared(raw, true)?;
    let failure = if failed < previous {
        "A private check failed. Its input and expected result stay local.".to_string()
    } else {
        format!(
            "Failed input and expected output: {}",
            serde_json::to_string(&p.cases.get(failed - previous).ok_or("example")?)?
        )
    };
    let text=format!("Correct this implementation of the original request. All prior tests will run again.\nRequest: {request}\n{failure}\nPrevious generated source: {}",serde_json::to_string(&p.code)?);
    let body = prompt(&text);
    check(body.len() <= 2048)?;
    Ok(body)
}

pub(in crate::work) fn control(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    action: Action,
) -> Result<Value> {
    let (s, state) = selection(db, id)?;
    // A note can supersede the task while a request is outstanding. A
    // terminal no-answer receipt may still close that exact reservation.
    if let Action::Settle {
        task,
        simulated,
        outcome,
        text: None,
        input: None,
        output: None,
    } = &action
    {
        check(state == "sending" && matches!(outcome.as_str(), "paused" | "unknown"))?;
        let table = claims(db, &s.task)?;
        let tx = db.transaction()?;
        check(tx.execute(&format!("UPDATE {table} SET state=? WHERE project=? AND task=? AND simulated=? AND state='sending'
            AND task IN (SELECT task FROM program_repair WHERE review_key=? AND serial IS NOT NULL AND candidate IS NULL)"),
            params![outcome,id,s.task,simulated,task])?==1)?;
        check(
            tx.execute(
                "UPDATE commit_job SET state=? WHERE task=? AND state='sending'",
                params![outcome, s.task],
            )? == 1,
        )?;
        log(
            &tx,
            id,
            &s.task,
            "instance",
            &format!("Correction outcome {outcome}. No retry or push."),
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":outcome}));
    }
    let job = current(db, root, anchor, &s, true, &state, 2)?;
    let record = load(db, &s.task, &job.raw)?.ok_or("no repair")?;
    let scope = scope(db, &s, &job, &record)?;
    let key = scope["task"].as_str().ok_or("key")?;
    let serial = scope["serial"].as_i64().ok_or("serial")?;
    let pending = state == "failed" && record.serial.is_none();
    let active = state == "sending"
        && record.serial == Some(serial)
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM program_repair WHERE task=? AND review_key=?)",
            params![s.task, key],
            |r| r.get::<_, bool>(0),
        )?;
    let tx = db.transaction()?;
    let transition = |next: &str| -> Result<()> {
        check(
            tx.execute(
                "UPDATE commit_job SET state=? WHERE task=? AND state=?",
                params![next, s.task, state],
            )? == 1,
        )?;
        check(
            tx.execute(
                &format!("UPDATE {} SET state=? WHERE task=? AND state=?", job.table),
                params![next, s.task, state],
            )? == 1,
        )
    };
    match action {
        Action::Disclosure { task } => check(pending && task == key)?,
        Action::Authorize {
            task,
            serial: expected,
            simulated,
        } => {
            check(pending && task == key && expected == serial && job.simulated == simulated)?;
            check(
                tx.execute(
                    "UPDATE program_repair SET serial=?,review_key=? WHERE task=? AND serial IS NULL",
                    params![serial, key, s.task],
                )? == 1,
            )?;
            transition("sending")?;
            history::commit(tx)?;
        }
        Action::Recheck {
            task,
            serial: expected,
            simulated,
        } => {
            check(active && task == key && expected == serial && job.simulated == simulated)?;
        }
        Action::Settle {
            task,
            simulated,
            outcome,
            text,
            input,
            output,
        } => {
            check(active && task == key && job.simulated == simulated)?;
            check(outcome == "answered")?;
            let next = {
                let raw = text.ok_or("missing answer")?;
                let i = input.ok_or("usage")?;
                let o = output.ok_or("usage")?;
                check((1..=922000).contains(&i) && (1..=128000).contains(&o))?;
                let label = if simulated {
                    "Simulated correction"
                } else {
                    "Unverified correction"
                };
                let summary = if let Ok(p) = prepared(&raw, true) {
                    check(tx.execute("UPDATE program_repair SET candidate=? WHERE task=? AND candidate IS NULL",params![raw,s.task])?==1)?;
                    Some(p.summary)
                } else {
                    None
                };
                let message = summary.as_deref().unwrap_or("Invalid correction. Stopped.");
                log(
                    &tx,
                    id,
                    &s.task,
                    if simulated { "codex" } else { "codex_live" },
                    &format!("{label}. {message}\nReported usage {i} input and {o} output."),
                )?;
                if summary.is_some() {
                    "checking"
                } else {
                    "invalid"
                }
            };
            transition(next)?;
            history::commit(tx)?;
            return Ok(json!({"state":next}));
        }
        Action::Next => return Err("private repair".into()),
    }
    Ok(scope)
}

fn selection(db: &Connection, id: &str) -> Result<(Selection, String)> {
    Ok(db.query_row("SELECT task,state FROM commit_job WHERE project=? AND change_key GLOB 'utility:*' AND state IN ('failed','sending')",
        [id],|r|Ok((Selection{project:id.into(),task:r.get(0)?},r.get(1)?)))?)
}

fn scope(db: &Connection, s: &Selection, job: &Job, record: &Record) -> Result<Value> {
    check(record.candidate.is_none())?;
    let previous = if job.table == "utility_claim" {
        utility::checks(db, &s.project, &s.task)?.len()
    } else {
        0
    };
    let prompt = correction(&job.request, &job.raw, record.failed, previous)?;
    let key = digest(&serde_json::to_vec(&(
        "program-repair-v1",
        &s.task,
        &record.original,
        record.failed,
        &prompt,
    ))?);
    let serial = crate::work::assisted::worker::serial(db)?.ok_or("account busy")?;
    Ok(json!({"project":s.project,"task":key,"prompt":prompt,"serial":serial}))
}

pub(super) fn offer(db: &Connection, root: &Path, anchor: &str, id: &str) -> Result<Value> {
    let (s, state) = selection(db, id)?;
    check(state == "failed")?;
    let job = current(db, root, anchor, &s, true, &state, 2)?;
    let record = load(db, &s.task, &job.raw)?.ok_or("no repair")?;
    check(record.serial.is_none())?;
    let value = scope(db, &s, &job, &record)?;
    Ok(json!({"task":value["task"],"prompt":value["prompt"]}))
}
