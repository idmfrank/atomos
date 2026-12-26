//! Operator-only handoff from an independent offline verifier. The workspace,
//! the provider and the repository cannot submit checks or choose filenames.
use super::super::{collection, readme};
use super::*;
use crate::{acquire, input};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    ordinal: usize,
    document: String,
    passed: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preview {
    project: String,
    source: i64,
    task: String,
    commit: String,
    html: String,
    suite: String,
    tested_html: String,
    tested_suite: String,
    checks: Vec<Evidence>,
    screenshot: Option<Picture>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Picture {
    png_hex: String,
    sha256: String,
}

fn with_image(original: String, hash: &str) -> String {
    digest(format!("preview-image-v1:{original}:{hash}").as_bytes())
}

fn validate(p: &Preview, docs: &BTreeMap<String, String>, a: &Assignment) -> Result<()> {
    check(
        !p.html.trim().is_empty()
            && p.html.len() <= 65536
            && !p.html.contains('\0')
            && !p.suite.trim().is_empty()
            && p.suite.len() <= 16384
            && !p.suite.contains('\0')
            && p.tested_html == digest(p.html.as_bytes())
            && p.tested_suite == digest(p.suite.as_bytes())
            && p.checks.len() == a.actions.len(),
    )?;
    for (i, evidence) in p.checks.iter().enumerate() {
        let page = docs
            .get(&format!("brief/task-{}.md", i + 1))
            .ok_or("document")?;
        check(
            evidence.ordinal == i + 1
                && (1..=128).contains(&evidence.passed)
                && evidence.document == digest(page.as_bytes())
                && a.actions[i].2.iter().all(|n| *n > 0 && *n <= i),
        )?;
    }
    Ok(())
}

pub(crate) fn control(anchor: &str) -> Result<Value> {
    let p: Preview = serde_json::from_slice(&input::read_frame(147456)?)?;
    let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
    check(enabled && crate::work::enabled(&db, anchor)?)?;
    crate::open(&db, anchor)?;
    let id = &p.project;
    let a = assignment(&db, id, p.source)?;
    let job = resolve(&db, &root, anchor, id, p.source, &a)?;
    check(job.documents && job.task == p.task)?;
    let (raw,created,oid): (String,i64,String) = db.query_row(
        "SELECT answer,created,oid FROM commit_job WHERE task=? AND project=? AND state='committed' AND change_key=? AND prompt=?",
        params![job.task,id,format!("records:{}",p.source),job.prompt],
        |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    check(oid == p.commit && oid.len() == 40 && oid.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let mut files = documents::package(&a, &raw)?;
    validate(&p, &files, &a)?;
    let path = &job.path;
    let reference = format!("refs/heads/atomos-{}", job.task);
    check(
        repository::output(
            path,
            &["show-ref", "--verify", "--hash", &reference],
            Some(42),
        )?
        .trim_end()
            == oid,
    )?;
    for (name, data) in &files {
        check(
            repository::output(
                path,
                &["cat-file", "blob", &format!("{oid}:{name}")],
                Some(4096),
            )? == *data,
        )?;
    }
    for name in ["index.html", "tests.cjs"] {
        check(super::super::artifacts::missing(&path.join(name))?)?;
        repository::untracked(path, name, name)?;
    }
    space(&root)?;
    let branch = digest(&serde_json::to_vec(&(
        "preview-v1",
        &job.task,
        &oid,
        &p.tested_html,
        &p.tested_suite,
        &p.checks,
    ))?);
    let branch = if let Some(image) = p.screenshot {
        let bytes = readme::png(&image.png_hex)?;
        check(digest(&bytes) == image.sha256)?;
        for name in ["README.md", "preview.png"] {
            check(super::super::artifacts::missing(&path.join(name))?)?;
            repository::untracked(path, name, name)?;
        }
        files.insert("preview.png".into(), image.png_hex);
        with_image(branch, &image.sha256)
    } else {
        branch
    };
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS preview_check(
        project TEXT NOT NULL,source INTEGER NOT NULL,ordinal INTEGER NOT NULL,
        task TEXT NOT NULL REFERENCES commit_job(task),branch TEXT NOT NULL,oid TEXT NOT NULL,
        passed INTEGER NOT NULL CHECK(passed BETWEEN 1 AND 128),
        PRIMARY KEY(project,source,ordinal),
        FOREIGN KEY(project,source,ordinal) REFERENCES planned_task(project,source,ordinal) ON DELETE CASCADE
        ) STRICT;",
    )?;
    let (prior,same):(usize,usize)=tx.query_row(
        "SELECT count(*),count(*) FILTER(WHERE branch=? AND task=?) FROM preview_check WHERE project=? AND source=?",
        params![branch,job.task,id,p.source],|r|Ok((r.get(0)?,r.get(1)?)))?;
    check(prior == 0 || (same == prior && prior == p.checks.len()))?;
    let commit = if prior > 0 {
        let prior_oid: String = tx.query_row(
            "SELECT oid FROM preview_check WHERE project=? AND source=? AND ordinal=1",
            params![id, p.source],
            |r| r.get(0),
        )?;
        let target = format!("refs/heads/atomos-{branch}");
        check(
            repository::output(path, &["show-ref", "--verify", "--hash", &target], Some(42))?
                .trim_end()
                == prior_oid,
        )?;
        prior_oid
    } else {
        files.insert("index.html".into(), p.html);
        files.insert("tests.cjs".into(), p.suite);
        // Sibling snapshot with regenerated documents. No checkout, server,
        // publication job, or execution of the submitted script.
        git::publish(path, &job.base, &branch, created, files)?
    };
    for e in &p.checks {
        if prior == 0 {
            tx.execute(
                "INSERT INTO preview_check VALUES(?,?,?,?,?,?,?)",
                params![id, p.source, e.ordinal, job.task, branch, commit, e.passed],
            )?;
            log(
                &tx,
                id,
                &job.task,
                "instance",
                &format!("Task {} passed {} offline checks.", e.ordinal, e.passed),
            )?;
        } else {
            check(tx.query_row("SELECT passed=? AND oid=? FROM preview_check WHERE project=? AND source=? AND ordinal=?",
                params![e.passed,commit,id,p.source,e.ordinal],|r|r.get::<_,bool>(0))?)?;
        }
    }
    if prior == 0 {
        log(&tx,id,&job.task,"instance",&format!("Local preview ready on atomos-{branch} at {commit}. Open Preview in this project to review the build. No push or deployment."))?;
        history::commit(tx)?;
    }
    Ok(json!({"branch":format!("atomos-{branch}"),"commit":commit,"checked":p.checks.len()}))
}

// Only the latest checked build for this project can receive a decision.
// The browser never supplies a path, branch, repository or executable bytes.
fn latest(db: &Connection, id: &str) -> Result<Option<(i64, String, String, String)>> {
    if !workspace::exists(db, "preview_check")? {
        return Ok(None);
    }
    Ok(db.query_row("SELECT source,task,branch,oid FROM preview_check WHERE project=? AND ordinal=1 ORDER BY source DESC LIMIT 1",
        [id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?)
}

pub(crate) fn verdict(db: &Connection, id: &str, oid: &str) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "preview_review")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT decision,note FROM preview_review WHERE project=? AND oid=?",
            params![id, oid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub(crate) fn summary(db: &Connection, id: &str) -> Result<Value> {
    if let Some((oid, _, _)) = collection::saved(db, id)? {
        let decision = verdict(db, id, &oid)?.map(|r| r.0);
        return Ok(json!({"commit":oid,"decision":decision,"collection":true}));
    }
    let Some((_, _, _, oid)) = latest(db, id)? else {
        return Ok(Value::Null);
    };
    let decision = verdict(db, id, &oid)?.map(|r| r.0);
    let mut view = json!({"commit":oid,"decision":decision});
    if workspace::exists(db, "preview_release")? {
        let delivery: Option<(String,String,String)> = db.query_row(
            "SELECT r.repository,d.state,d.task FROM preview_release r JOIN github_delivery d USING(task,project)
             WHERE r.project=? AND r.oid=?", params![id,oid], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        if let Some((repository, state, task)) = delivery {
            view["delivery"] = json!({"repository":repository,"state":state});
            if let Some(tip) = super::super::github_merge::tip(db, &task)? {
                view["delivery"]["default_tip"] = json!(tip);
            }
        }
    }
    Ok(view)
}

struct Checked {
    task: String,
    branch: String,
    base: String,
    created: i64,
    html: String,
    suite: String,
    docs: BTreeMap<String, String>,
    checks: Vec<Evidence>,
    assignment: Assignment,
}

// A pending or rejected preview must never silently fall back to HEAD.
pub(in crate::work) fn source_for_tasks(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
) -> Result<Option<String>> {
    if collection::saved(db, id)?.is_some() {
        return Err("collection revision required".into());
    }
    let Some((_, _, _, oid)) = latest(db, id)? else {
        return Ok(None);
    };
    check(verdict(db, id, &oid)?.is_some_and(|(v, _)| v == "accepted"))?;
    checked_file(db, root, anchor, id, &oid)?;
    Ok(Some(oid))
}

fn checked_file(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
) -> Result<Checked> {
    let (source, task, branch, expected) = latest(db, id)?.ok_or("missing preview")?;
    check(oid == expected && oid.len() == 40 && oid.bytes().all(|b| b.is_ascii_hexdigit()))?;
    check(branch.len() == 64 && branch.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let a = assignment(db, id, source)?;
    let job = resolve(db, root, anchor, id, source, &a)?;
    check(job.documents && job.task == task)?;
    let (raw,parent,created):(String,String,i64)=db.query_row("SELECT answer,oid,created FROM commit_job WHERE project=? AND task=? AND state='committed' AND prompt=? AND change_key=?",
        params![id,task,job.prompt,format!("records:{source}")],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let mut docs = documents::package(&a, &raw)?;
    let reference = format!("refs/heads/atomos-{branch}");
    let read = |name: &str, n| {
        repository::output(
            &job.path,
            &[
                "--no-replace-objects",
                "cat-file",
                "blob",
                &format!("{oid}:{name}"),
            ],
            Some(n),
        )
    };
    check(
        repository::output(
            &job.path,
            &["show-ref", "--verify", "--hash", &reference],
            Some(42),
        )?
        .trim_end()
            == oid,
    )?;
    let html = read("index.html", 65536)?;
    let suite = read("tests.cjs", 16384)?;
    let mut checks = vec![];
    let mut q=db.prepare("SELECT ordinal,passed FROM preview_check WHERE project=? AND source=? AND task=? AND branch=? AND oid=? ORDER BY ordinal LIMIT 13")?;
    let mut rows = q.query(params![id, source, task, branch, oid])?;
    while let Some(row) = rows.next()? {
        let ordinal: usize = row.get(0)?;
        check(ordinal == checks.len() + 1)?;
        let name = format!("brief/task-{ordinal}.md");
        let doc = docs.get(&name).ok_or("missing document")?;
        check(read(&name, 4096)? == *doc)?;
        checks.push(Evidence {
            ordinal,
            passed: row.get(1)?,
            document: digest(doc.as_bytes()),
        });
    }
    check(!checks.is_empty() && checks.len() == a.actions.len())?;
    let plain = digest(&serde_json::to_vec(&(
        "preview-v1",
        &task,
        &parent,
        digest(html.as_bytes()),
        digest(suite.as_bytes()),
        &checks,
    ))?);
    if branch != plain {
        let bytes = repository::output_bytes(
            &job.path,
            &[
                "--no-replace-objects",
                "cat-file",
                "blob",
                &format!("{oid}:preview.png"),
            ],
            Some(24576),
        )?;
        check(branch == with_image(plain, &digest(&bytes)))?;
        let encoded = bytes
            .iter()
            .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
                use std::fmt::Write;
                write!(s, "{b:02x}").unwrap();
                s
            });
        readme::png(&encoded)?;
        docs.insert("preview.png".into(), encoded);
    }
    Ok(Checked {
        task,
        branch,
        base: job.base.1,
        created,
        html,
        suite,
        docs,
        checks,
        assignment: a,
    })
}

// Bind the disclosure to the installed policy without exposing it to the browser.
fn target(
    db: &Connection,
    id: &str,
    oid: &str,
    task: &str,
) -> Result<Option<(String, String, String)>> {
    let Some((repo, policy)) = super::super::github::destination(db, id)? else {
        return Ok(None);
    };
    let live:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM commit_event WHERE project=?1 AND task=?2 AND actor='codex_live')
        AND NOT EXISTS(SELECT 1 FROM commit_event WHERE project=?1 AND task=?2 AND actor='codex')",
        params![id,task],|r|r.get(0))?;
    if !live {
        return Ok(None);
    }
    let key = digest(&serde_json::to_vec(&(
        "accept-app-v1",
        id,
        oid,
        task,
        &repo,
        &policy,
        workspace::trash_revision(db, id)?,
    ))?);
    Ok(Some((repo, policy, key)))
}

pub(crate) fn release_oid(db: &Connection, id: &str, task: &str) -> Result<String> {
    Ok(db.query_row(
        "SELECT oid FROM preview_release WHERE project=? AND task=?",
        params![id, task],
        |r| r.get(0),
    )?)
}

pub(crate) fn package(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    oid: &str,
) -> Result<Value> {
    let (_, _, key) = target(db, id, oid, task)?.ok_or("inactive destination")?;
    check(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM preview_release JOIN preview_review USING(project,oid)
         WHERE project=? AND task=? AND oid=? AND target=? AND decision='accepted')",
        params![id, task, oid, key],
        |r| r.get::<_, bool>(0),
    )?)?;
    let b = checked_file(db, root, anchor, id, oid)?;
    check(b.task == task)?;
    let mut files = b.docs;
    files.insert("index.html".into(), b.html);
    files.insert("tests.cjs".into(), b.suite);
    super::super::readme::add(
        &root.join(id).join("checkout"),
        &b.base,
        Some(oid),
        &mut files,
    )?;
    Ok(json!({"files":files,"base":b.base,"created":b.created,"preview":b.branch}))
}

fn chunk(oid: &str, part: usize, html: &str) -> Result<Value> {
    check(part < 3 && html.len() <= 65536)?;
    let bytes = html.as_bytes().chunks(24000).nth(part).ok_or("part")?;
    let data: String = bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            use std::fmt::Write;
            write!(s, "{b:02x}").unwrap();
            s
        });
    let result = json!({"commit":oid,"part":part,"data":data,"size":html.len(),"digest":digest(html.as_bytes())});
    Ok(result)
}

pub(crate) fn files(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
    slot: Option<usize>,
    part: Option<usize>,
) -> Result<Value> {
    #[cfg(feature = "conversation-build")]
    let program = crate::work::implementation::commit::program::conversation::utility::delivery(
        db, root, anchor, id, oid,
    )?;
    #[cfg(not(feature = "conversation-build"))]
    let program: Option<BTreeMap<String, String>> = None;
    let files = if let Some(files) = program {
        files
    } else if collection::saved(db, id)?.is_some() {
        collection::checked(db, root, anchor, id, oid)?.files
    } else {
        let b = checked_file(db, root, anchor, id, oid)?;
        let mut files = b.docs;
        files.remove("preview.png");
        files.insert("index.html".into(), b.html);
        files.insert("tests.cjs".into(), b.suite);
        files
    };
    match (slot, part) {
        (None, None) => Ok(json!({"commit":oid,"files":files.keys().collect::<Vec<_>>()})),
        (Some(i), Some(n)) => {
            let (name, body) = files.iter().nth(i).ok_or("file")?;
            let mut result = chunk(oid, n, body)?;
            result["name"] = json!(name);
            Ok(result)
        }
        _ => Err("file selection".into()),
    }
}

pub(crate) fn load(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
    part: usize,
) -> Result<Value> {
    if collection::saved(db, id)?.is_some() {
        let b = collection::checked(db, root, anchor, id, oid)?;
        let mut r = chunk(oid, part, &b.files["app/index.html"])?;
        if part == 0 {
            r["tests"] = json!(b.checks);
            r["review"] = json!(verdict(db, id, oid)?);
            r["collection_scope"] = json!(b.scope);
        }
        return Ok(r);
    }
    // A full 64 KiB UTF-8 file can exceed the bridge limit after JSON escaping.
    let Checked {
        task,
        html,
        checks,
        assignment: a,
        docs,
        ..
    } = checked_file(db, root, anchor, id, oid)?;
    let mut result = chunk(oid, part, &html)?;
    if part == 0 {
        result["tests"] = json!(checks
            .iter()
            .zip(a.actions)
            .map(|(e, (_, check, _))| json!({"passed":e.passed,"check":check}))
            .collect::<Vec<_>>());
        result["review"] = json!(verdict(db, id, oid)?);
        if result["review"].is_null() {
            if let Some((repository, _, key)) = target(db, id, oid, &task)? {
                result["publish"] = json!({"repository":repository,"auto_merge":super::super::github_merge::branch(db,id)?,"target":super::super::github_merge::bind(db,id,key)?,"branch":format!("atomos-{task}"),"screenshot":docs.contains_key("preview.png")});
            }
        }
    }
    Ok(result)
}

pub(crate) struct Decision<'a> {
    pub commit: &'a str,
    pub decision: &'a str,
    pub note: &'a str,
    pub publish: Option<&'a str>,
    pub scope: Option<&'a str>,
}
pub(crate) fn review(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    Decision {
        commit: oid,
        decision,
        note,
        publish,
        scope,
    }: Decision<'_>,
) -> Result<Value> {
    check(
        matches!(decision, "accepted" | "changes")
            && (decision == "accepted" || !note.trim().is_empty())
            && note.len() <= 512
            && !note.chars().any(|c| c.is_control() && c != '\n'),
    )?;
    let (task, dest) = if collection::saved(db, id)?.is_some() {
        let b = collection::checked(db, root, anchor, id, oid)?;
        check(publish.is_none() && scope == Some(b.scope.as_str()))?;
        (b.task, None)
    } else {
        check(scope.is_none())?;
        let task = checked_file(db, root, anchor, id, oid)?.task;
        let dest = if decision == "accepted" {
            target(db, id, oid, &task)?
        } else {
            None
        };
        (task, dest)
    };
    check(
        dest.as_ref()
            .map(|(_, _, k)| super::super::github_merge::bind(db, id, k.clone()))
            .transpose()?
            .as_deref()
            == publish,
    )?;
    if let Some((prior, text)) = verdict(db, id, oid)? {
        check(prior == decision && text == note)?;
    } else {
        space(root)?;
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS preview_review(
             project TEXT NOT NULL REFERENCES project(id),oid TEXT NOT NULL,
             decision TEXT NOT NULL CHECK(decision IN ('accepted','changes')),note TEXT NOT NULL,
             PRIMARY KEY(project,oid)) STRICT;",
        )?;
        tx.execute(
            "INSERT INTO preview_review VALUES(?,?,?,?)",
            params![id, oid, decision, note],
        )?;
        let label = if decision == "accepted" {
            "Accepted preview"
        } else {
            "Requested changes to preview"
        };
        log(
            &tx,
            id,
            &task,
            "owner",
            format!("{label} {}. {note}", &oid[..12]).trim_end(),
        )?;
        if let Some((repo, policy, key)) = dest {
            tx.execute_batch("CREATE TABLE IF NOT EXISTS preview_release(
                task TEXT PRIMARY KEY REFERENCES github_delivery(task),
                project TEXT NOT NULL,oid TEXT NOT NULL,repository TEXT NOT NULL,target TEXT NOT NULL,
                UNIQUE(project,oid),FOREIGN KEY(project,oid) REFERENCES preview_review(project,oid)) STRICT;")?;
            tx.execute(
                "INSERT INTO github_delivery(task,project,policy,state) VALUES(?,?,?,'queued')",
                params![task, id, policy],
            )?;
            crate::work::queue::stamp(&tx, id, "delivery", &task)?;
            tx.execute(
                "INSERT INTO preview_release VALUES(?,?,?,?,?)",
                params![task, id, oid, repo, key],
            )?;
            log(
                &tx,
                id,
                &task,
                "instance",
                &format!("Accepted build {oid} queued for {repo} on atomos-{task}."),
            )?;
        }
        history::commit(tx)?;
    }
    Ok(json!({"commit":oid,"decision":decision}))
}
