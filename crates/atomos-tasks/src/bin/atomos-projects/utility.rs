//! A browser grant covers one saved computation. The queue consumes only the
//! corresponding settled proposal, never a private trial or a planning reply.
use super::*;

type Cases = Vec<(Value, Value)>;
type Files = BTreeMap<String, String>;

fn supported(text: &str) -> bool {
    let s = text.to_ascii_lowercase();
    let words = s
        .split(|c: char| !c.is_ascii_alphanumeric())
        .collect::<BTreeSet<_>>();
    (words.contains("cli")
        || s.contains("command-line")
        || s.contains("command line")
        || (words.contains("json")
            && ["tool", "input", "output", "function", "utility"]
                .iter()
                .any(|w| words.contains(w))))
        && supported_change(text)
}
pub(super) fn supported_change(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let words = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .collect::<BTreeSet<_>>();
    ![
        "browser",
        "website",
        "html",
        "gui",
        "desktop",
        "server",
        "database",
        "network",
        "upload",
        "api",
        "web",
        "filesystem",
    ]
    .iter()
    .any(|w| words.contains(w))
}

// Pre-existing examples are optional and stay local. Never discard malformed
// structured requirements or convert free-form criteria into passing checks.
fn pinned(a: &Assignment) -> Result<Cases> {
    let mut seen = BTreeSet::new();
    let mut tests = vec![];
    for (_, criterion, _) in &a.actions {
        if let Some(raw) = criterion.strip_prefix("Examples ") {
            let group: Cases = serde_json::from_str(raw)?;
            check(!group.is_empty())?;
            for (input, expected) in group {
                check(
                    tests.len() < 8
                        && input.to_string().len() <= 512
                        && expected.to_string().len() <= 768
                        && seen.insert(input.to_string()),
                )?;
                tests.push((input, expected));
            }
        }
    }
    Ok(tests)
}

// Each independently approved computation gets a new local branch. Only
// completed, tested delegations may coexist. Never inherit their source.
pub(crate) fn independent(db: &Connection, id: &str, pos: i64, text: &str) -> Result<String> {
    if workspace::exists(db, "mcp_delegation")? {
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_delegation d
        WHERE d.project=? AND d.source<>? AND (d.taken IS NULL OR d.units IS NULL OR
        d.total IS NULL OR d.passed IS NOT d.total OR coalesce(d.pinned,0)<3 OR NOT EXISTS
        (SELECT 1 FROM commit_job j WHERE j.project=d.project AND j.task=d.task
        AND j.state='committed' AND j.oid IS NOT NULL AND j.change_key='utility:'||d.source)))",
            params![id, pos],
            |r| r.get::<_, bool>(0),
        )?)?;
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_job j
        WHERE j.project=? AND NOT EXISTS(SELECT 1 FROM mcp_delegation d
        WHERE d.project=j.project AND d.task=j.task AND j.change_key='utility:'||d.source))",
            [id],
            |r| r.get::<_, bool>(0),
        )?)?;
    } else {
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=?)",
            [id],
            |r| r.get::<_, bool>(0),
        )?)?;
    }
    let a = assignment(db, id, pos)?;
    let checks = pinned(&a)?;
    check((3..=8).contains(&checks.len()))?;
    body(text, false)
}

pub(crate) fn request(
    db: &Connection,
    id: &str,
    pos: i64,
    text: &str,
    planned: bool,
) -> Result<String> {
    if planned && workspace::exists(db,"mcp_delegation")? && db.query_row(
       "SELECT EXISTS(SELECT 1 FROM mcp_delegation WHERE project=? AND source=? AND taken IS NOT NULL)",
       params![id,pos],|r|r.get::<_,bool>(0))? {
        return independent(db,id,pos,text)
    }
    check(!db.query_row(
        "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND change_key<>?)",
        params![id, format!("utility:{pos}")],
        |r| r.get::<_, bool>(0),
    )?)?;
    if planned {
        let a = assignment(db, id, pos)?;
        let mut owner = a.sources.join(" ");
        for (_, decision) in &a.decisions {
            owner.push(' ');
            owner.push_str(decision);
        }
        check(supported(&owner))?;
        pinned(&a)?;
    }
    body(text, planned)
}
fn body(text: &str, planned: bool) -> Result<String> {
    if !planned {
        // A single-turn build needs an explicit machine-readable interface.
        // Never consume an ambiguous planning turn or a recovered fragment.
        let lower = text.to_ascii_lowercase();
        check(
            supported(text)
                && lower
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|w| w == "json")
                && ["return ", "output ", "produce "]
                    .iter()
                    .any(|w| lower.contains(w)),
        )?;
    }
    let body = prompt(text);
    check(body.len() <= 2048)?;
    Ok(body)
}

pub(crate) fn offer(db: &Connection, root: &Path, anchor: &str, id: &str) -> Result<Value> {
    if update::pending(db, id)? {
        return update::offer(db, root, anchor, id);
    }
    if repair::exists(db, id)? {
        return repair::offer(db, root, anchor, id);
    }
    check(!db.query_row(
        "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=?)",
        [id],
        |r| r.get::<_, bool>(0),
    )?)?;
    let (pos, text, plan) = if let Some((pos, text, key)) = saved(db, id, 0)? {
        if workspace::exists(db, "utility_claim")? {
            check(!db.query_row(
                "SELECT EXISTS(SELECT 1 FROM utility_claim WHERE project=? AND position=?)",
                params![id, pos],
                |r| r.get::<_, bool>(0),
            )?)?;
        }
        (pos, text, Some(key))
    } else {
        let (page, selection) = crate::work::planning_page(
            db,
            id,
            history::Action::Page {
                before: None,
                after: None,
                query: None,
            },
        )?;
        let choice = selection.ok_or("no request")?;
        check(
            page["planning_task"] == choice.key
                && page["resume"].is_null()
                && choice.earlier.is_none(),
        )?;
        (choice.pos, choice.text, None)
    };
    let prompt = request(db, id, pos, &text, plan.is_some())?;
    let (_, _, task) = binding(db, root, anchor, id, pos, &prompt, plan.as_deref(), true)?;
    Ok(json!({"task":task,"prompt":prompt}))
}

fn assigned(db: &Connection, id: &str, task: &str) -> Result<Assignment> {
    let pos = db.query_row(
        "SELECT position FROM utility_claim WHERE project=? AND task=?",
        params![id, task],
        |r| r.get(0),
    )?;
    assignment(db, id, pos)
}
pub(super) fn checks(db: &Connection, id: &str, task: &str) -> Result<Cases> {
    pinned(&assigned(db, id, task)?)
}

pub(super) fn specs(db: &Connection, id: &str, task: &str, files: &mut Files) -> Result<()> {
    let a = assigned(db, id, task)?;
    let description = files
        .remove("program/openspec/specs/task-1/spec.md")
        .ok_or("missing description")?;
    files.insert(
        "program/openspec/specs/application/spec.md".into(),
        description,
    );
    records::add_specs(&a, "program", files);
    Ok(())
}

pub(crate) fn next(db: &Connection, anchor: &str) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(None);
    }
    Ok(db.query_row("SELECT j.project,j.task FROM commit_job j JOIN workspace_member w USING(project)
         WHERE w.anchor=? AND j.state='checking' AND (j.change_key GLOB 'utility:*' OR j.change_key GLOB 'update:*') ORDER BY j.rowid LIMIT 1",
         [anchor],|r|Ok((r.get(0)?,r.get(1)?))).optional()?)
}

// Only the workspace supervisor calls this. During checks the catalog is
// unlocked. Revalidate before Git and never reissue a provider request.
pub(crate) fn step(anchor: &str, project: String, task: String) -> Result<()> {
    {
        let (_lock, _, db, _) = crate::acquire(false, false, true)?;
        let update: bool = db.query_row(
            "SELECT change_key GLOB 'update:*' FROM commit_job WHERE project=? AND task=?",
            params![project, task],
            |r| r.get(0),
        )?;
        if update {
            drop(db);
            drop(_lock);
            return update::step(anchor, &project, &task);
        }
    }
    let s = Selection { project, task };
    if run(anchor, &s, true).is_ok() {
        return Ok(());
    }
    let (_lock, _, mut db, ready) = crate::acquire(false, false, true)?;
    check(ready && crate::work::enabled(&db, anchor)?)?;
    workspace::member(&db, anchor, &s.project)?;
    let table = claims(&db, &s.task)?;
    let tx = db.transaction()?;
    if tx.execute("UPDATE commit_job SET state='blocked' WHERE project=? AND task=? AND state='checking' AND change_key GLOB 'utility:*'",params![s.project,s.task])?==1{
        check(tx.execute(&format!("UPDATE {table} SET state='blocked' WHERE task=? AND state='checking'"),[&s.task])?==1)?;
        log(&tx,&s.project,&s.task,"instance","Application checks stopped. The project changed or verification was unavailable. Inspect the local branch before continuing. No new request.")?;
        history::commit(tx)?;
    }
    Ok(())
}

pub(crate) fn annotate(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    page: &mut Value,
) -> Result<()> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(());
    }
    let direct = page["planning_task"].is_string();
    let progress = &mut page["progress"];
    if !direct && !db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND state='committed' AND change_key GLOB 'utility:*')",[id],|r|r.get::<_,bool>(0))?
        && progress["saved_tasks"].as_i64().unwrap_or(0) == 0
        && progress["last_build"].is_null()
    {
        return Ok(());
    }
    let result=db.query_row("SELECT state,oid FROM commit_job WHERE project=? AND change_key GLOB 'utility:*' ORDER BY rowid DESC LIMIT 1",
        [id], |r| Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?))).optional()?;
    if let Some((state, oid)) = result {
        progress["utility_state"] = json!(state);
        if state == "failed" {
            if let Ok(view) = repair::offer(db, root, anchor, id) {
                progress["repair_task"] = view["task"].clone();
            }
        }
        if oid.is_some() {
            update::annotate(db, root, anchor, id, progress)?;
        }
        return Ok(());
    }
    if workspace::exists(db, "utility_claim")? {
        if let Some(state)=db.query_row("SELECT state FROM utility_claim WHERE project=? AND state IN ('sending','paused','unknown') ORDER BY rowid DESC LIMIT 1",[id],|r|r.get::<_,String>(0)).optional()? {
            progress["utility_state"]=json!(state);
        }
    }
    if progress["github_linked"] == false && progress["last_build"].is_null() {
        if let Ok(review) = offer(db, root, anchor, id) {
            progress["utility_task"] = review["task"].clone();
        }
    }
    Ok(())
}

// A request can name only a recorded commit. Reconstruct its closed package
// and verify the ref and bytes before offering any file for download.
pub(crate) fn delivery(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
) -> Result<Option<Files>> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(None);
    }
    let row=db.query_row("SELECT task,answer FROM commit_job WHERE project=? AND oid=? AND state='committed' AND change_key GLOB 'utility:*'",
        params![id,oid],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
    let Some((task, raw)) = row else {
        return update::delivery(db, root, anchor, id, oid);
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
    let table = claims(db, &task)?;
    let mut text: String = db.query_row(
        &format!(
            "SELECT m.body FROM {table} c JOIN message_event m USING(project,position)
         WHERE c.project=? AND c.task=? AND c.state='committed'"
        ),
        params![id, task],
        |r| r.get(0),
    )?;
    let mut package = prepared(&raw, true)?;
    // Match the worker: combine generated examples before adding saved checks.
    if let Some(repair) = repair::load(db, &task, &raw)? {
        repair.apply(&mut package)?;
    }
    if table == "utility_claim" {
        let a = assigned(db, id, &task)?;
        text = a.sources.join(" ");
        for (q, r) in &a.decisions {
            text.push_str(&format!("\nQuestion: {q}\nDecision: {r}"));
        }
        package.cases.splice(0..0, pinned(&a)?);
    }
    let mut result = files(&text, package)?;
    if table == "utility_claim" {
        specs(db, id, &task, &mut result)?;
    }
    readme::add(&repo, "unborn", Some(oid), &mut result)?;
    for (path, body) in &result {
        check(
            repository::output(
                &repo,
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{oid}:{path}"),
                ],
                Some(65536),
            )? == *body,
        )?;
    }
    Ok(Some(result))
}
