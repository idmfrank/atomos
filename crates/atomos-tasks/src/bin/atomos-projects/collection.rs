//! Local compiler for a bounded text collection. Requests supply labels, never code.
//! The assignment binds one current message, local Git base and renderer version.
use super::*;
use std::{
    collections::BTreeMap,
    process::{Command, Stdio},
};

#[path = "collection/files.rs"]
pub(super) mod documents;

const HTML: &str = include_str!("collection/index.html");
const MODEL: &str = include_str!("collection/model.js");
const VIEW: &str = include_str!("collection/view.js");
const TESTS: &str = include_str!("collection/checks.js");
pub(crate) const FILE_STEP: (&str, &str) = documents::STEP;
pub(super) const STEPS:[(&str,&str);4]=[
 ("List cards with the selected fields","Opening the collection returns every field in order."),
 ("Add, edit and remove cards","Editing one card preserves the others. Removing it deletes only that card."),
 ("Filter and search","Search covers every field, combines with the selected filter and clears without changing data."),
 ("Keep data in this browser","Reopening restores saved edits and removals. A failed write preserves the last saved version.")
];

fn steps(document: bool) -> [(&'static str, &'static str); 4] {
    let mut steps = STEPS;
    if document {
        steps[3] = documents::STEP;
    }
    steps
}

pub(super) fn requires_browser(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "without files",
        "without a file",
        "no file",
        "no external file",
        "no separate file",
        "browser storage only",
        "only browser storage",
        "browser only",
        "browser-only",
        "browser profile only",
        "do not use files",
        "don't use files",
        "only in the browser",
        "only in this browser",
    ]
    .iter()
    .any(|s| text.contains(s))
}

pub(super) fn fields(text: &str) -> Option<Vec<String>> {
    if text.len() > 8192 {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let words = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>();
    let has = |choices: &[&str]| words.iter().any(|w| choices.contains(w));
    if !has(&["offline", "local", "locally"])
        || !has(&["browser", "web"])
        || !has(&["cards", "card", "records", "entries"])
        || !has(&["add", "adding", "create"])
        || !has(&["edit", "editing", "update"])
        || !has(&["remove", "removing", "delete", "deleting"])
        || !has(&["search", "searching"])
        || !has(&[
            "save",
            "retain",
            "persist",
            "storage",
            "reopen",
            "reopened",
            "reloading",
        ])
        || has(&[
            "sync",
            "upload",
            "server",
            "share",
            "collaborate",
            "export",
            "import",
            "login",
            "sort",
            "notifications",
            "images",
            "photos",
            "payments",
            "attachments",
            "encryption",
            "markdown",
            "analytics",
            "deploy",
            "download",
            "password",
            "script",
            "execute",
            "reminders",
            "calculate",
            "totals",
            "authentication",
            "except",
            "never",
            "disable",
            "email",
            "cloud",
            "tags",
            "photo",
            "map",
            "geolocation",
            "encrypt",
            "autosave",
            "backup",
            "ai",
            "reminder",
        ])
        || [
            "without search",
            "without editing",
            "without saving",
            "without storage",
            "without local",
            "do not save",
            "do not store",
            "no persistence",
            "no editing",
            "no search",
            "no storage",
            "do not persist",
        ]
        .iter()
        .any(|bad| lower.contains(bad))
    {
        return None;
    }
    for line in lower.lines().filter_map(|line| line.strip_prefix("task: ")) {
        if ![
            " fields", "adding", "editing", "remov", "delet", "filter", "search", "save", "retain",
            "persist", "reopen",
        ]
        .iter()
        .any(|part| line.contains(part))
        {
            return None;
        }
    }
    let needle = " fields";
    let mut found = Vec::new();
    for (end, _) in lower.match_indices(needle) {
        let line = lower[..end].rsplit(['\n', '.', '!', '?']).next()?;
        let Some((_, raw)) = line.rsplit_once(" with ") else {
            continue;
        };
        let clean = raw.replace(", and ", ",").replace(" and ", ",");
        let mut labels = Vec::new();
        for label in clean.split(',').map(str::trim) {
            if !(1..=28).contains(&label.len())
                || label.split_whitespace().count() > 3
                || !label.bytes().all(|c| c.is_ascii_lowercase() || c == b' ')
            {
                return None;
            }
            let label = format!("{}{}", label[..1].to_ascii_uppercase(), &label[1..]);
            if labels.contains(&label) {
                return None;
            }
            labels.push(label);
        }
        if !(2..=6).contains(&labels.len()) {
            return None;
        }
        found.push(labels);
    }
    if found.len() != 1 {
        return None;
    }
    let labels = found.pop()?;
    let filter = labels[1].to_ascii_lowercase();
    let requests: Vec<_> = lower.match_indices("filter ").collect();
    if requests.len() != 1 {
        return None;
    }
    let tail = lower[requests[0].0..].split(['.', '\n', ',']).next()?;
    let value = tail.split_once(" by ")?.1;
    if value != filter && !value.starts_with(&format!("{filter} and ")) {
        return None;
    }
    Some(labels)
}

struct PlanData {
    document: bool,
    pos: i64,
    name: String,
    fields: Vec<String>,
    path: PathBuf,
    base: (String, String),
    task: String,
}

pub(super) fn source(db: &Connection, id: &str, pos: i64) -> Result<(String, String, String)> {
    let (text,name,path):(String,String,String)=db.query_row(
 "SELECT m.body,p.name,p.checkout FROM planning_turn t JOIN message_event m USING(project,position)
 JOIN project p ON p.id=m.project WHERE t.project=? AND t.position=? AND m.revision=1 AND m.target=m.position AND m.body IS NOT NULL",
 params![id,pos],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    Ok((text, name, path))
}
fn resolve(db: &Connection, id: &str, pos: i64) -> Result<PlanData> {
    let (text, name, path) = source(db, id, pos)?;
    let fields = fields(&text).ok_or("unsupported")?;
    let path = PathBuf::from(path);
    let base = repository::base(&path)?;
    check(base.1 == "unborn" && github::status(db, id)?["linked"] == false)?;
    // New collections default to a portable file. Preserve explicit browser
    // storage requests and the original binding for already queued jobs.
    let requested = text.to_ascii_lowercase();
    let mut document = !requires_browser(&requested)
        && ![
            "browser storage",
            "browser profile",
            "localstorage",
            "indexeddb",
        ]
        .iter()
        .any(|s| requested.contains(s));
    if workspace::exists(db, "commit_job")?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND change_key=?)",
            params![id, format!("collection:{pos}")],
            |r| r.get::<_, bool>(0),
        )?
    {
        document = false;
    }
    let mut task = digest(&serde_json::to_vec(&(
        "local-collection-v1",
        id,
        pos,
        workspace::trash_revision(db, id)?,
        &name,
        &text,
        &base,
        &fields,
        HTML,
        MODEL,
        TESTS,
        VIEW,
        STEPS,
    ))?);
    if document {
        task = digest(&serde_json::to_vec(&(task, documents::version()))?);
    }
    Ok(PlanData {
        document,
        pos,
        name,
        fields,
        path,
        base,
        task,
    })
}

pub(crate) fn offer(db: &Connection, id: &str, pos: i64, text: &str) -> Option<Value> {
    fields(text)?;
    let p = resolve(db, id, pos).ok()?;
    Some(json!({"route":"collection","target":p.task,"fields":p.fields,"document":p.document}))
}

fn ready(db: &Connection, root: &Path, anchor: &str, id: &str, p: &PlanData) -> Result<()> {
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    check(
        p.path == root.join(id).join("checkout")
            && crate::dialog::describe(db, id)?["phase"] == "closed",
    )?;
    check(!db.query_row("SELECT EXISTS(SELECT 1 FROM assignment WHERE project=? AND state IN ('queued','running','awaiting_proposal'))",[id],|r|r.get::<_,bool>(0))?)?;
    space(root)?;
    git::inspect(&p.path)
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: &str,
    target: &str,
) -> Result<Value> {
    let head: i64 = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    let pos = history::position(id, source, head)?;
    check(pos == head && !crate::work::plans_for_source(db, id, pos)?)?;
    let p = resolve(db, id, pos)?;
    check(p.task == target)?;
    ready(db, root, anchor, id, &p)?;
    let tx = db.transaction()?;
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS collection_step(
 task TEXT NOT NULL REFERENCES commit_job(task),source INTEGER NOT NULL,ordinal INTEGER NOT NULL,
 action TEXT NOT NULL, acceptance TEXT NOT NULL, dependencies TEXT NOT NULL,PRIMARY KEY(task,ordinal)) STRICT;")?;
    check(!tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=?)",
        [id],
        |r| r.get::<_, bool>(0),
    )?)?;
    tx.execute("INSERT INTO commit_job(task,project,change_key,state,created) VALUES(?,?,?,'collection_pending',?)",params![target,id,format!("{}:{pos}",if p.document {"collection-files"}else{"collection"}),now()?])?;
    for (i, (action, accept)) in steps(p.document).iter().enumerate() {
        let deps = DEPENDENCIES[i];
        tx.execute(
            "INSERT INTO collection_step VALUES(?,?,?,?,?,?)",
            params![target, pos, i + 1, action, accept, deps],
        )?;
    }
    log(&tx,id,target,"instance","Queued four tasks for an offline card collection. The local builder supports these fields, editing, search, filtering and storage. No model or GitHub request is needed.")?;
    history::commit(tx)?;
    Ok(json!({"state":"queued","task":target}))
}

fn render(name: &str, labels: &[String], task: &str) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let data = json!({"fields":labels,"name":name,"key":format!("collection-{}",&task[..32])})
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    files.insert("app/index.html".into(),format!("{HTML}<script type=\"application/json\" id=\"profile\">{data}</script>\n<script>\n{MODEL}\n{VIEW}\n</script>\n</html>\n"));
    files.insert(
        "app/tests.js".into(),
        format!("{MODEL}\n{TESTS}\nexercise({});\n", labels.len()),
    );
    files.insert("app/README.md".into(),format!("# Offline card collection\n\nOpen index.html directly in a regular desktop browser. No installation, network access or account is needed. Add up to 500 cards. The first field is required. Search any field or filter by {}.\n\nFields in order: {}.\n\nData belongs to this file location and browser profile. Keep the file at the same location. Clearing browser storage can remove all cards. Private windows and some file policies may not preserve data. No data is sent elsewhere.\n\nRun `node tests.js` to exercise the local data model. Check the interface and reopen the same file separately. See the four requirements in [OpenSpec](openspec/specs/).\n",labels[1],labels.join(", ")));
    for (i, (action, accept)) in STEPS.iter().enumerate() {
        let n = i + 1;
        files.insert(format!("app/openspec/specs/task-{n}/spec.md"),format!("# Collection task {n}\n\n## Purpose\n\nDefine the behavior of an offline text collection.\n\n## Requirements\n\n### Requirement: {action}\nThe application SHALL support the following behavior.\n\n    {action}\n\n#### Scenario: Local use {n}\n- **WHEN** the owner uses the collection with sample cards\n- **THEN** {accept}\n"));
    }
    files
}

pub(super) fn test(code: &str) -> Result<()> {
    // No checkout, generated strings or request text enter the interpreter.
    let result = Command::new("/usr/bin/timeout")
        .args([
            "-k",
            "1",
            "3",
            "/usr/bin/node",
            "--no-addons",
            "--max-old-space-size=24",
            "-e",
            code,
        ])
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    check(result.success())
}

pub(crate) fn step(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    only: Option<&str>,
) -> Result<bool> {
    if !workspace::exists(db, "collection_step")? {
        return Ok(false);
    }
    let Some((id,task,pos,created))=db.query_row("SELECT j.project,j.task,s.source,j.created FROM commit_job j JOIN collection_step s USING(task)
 WHERE s.ordinal=1 AND j.state='collection_pending' AND (?1 IS NULL OR j.task=?1) ORDER BY j.rowid LIMIT 1",[only],
 |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?))).optional()? else{return Ok(false)};
    let run = || -> Result<String> {
        let p = resolve(db, &id, pos)?;
        check(p.task == task && p.pos == pos)?;
        ready(db, root, anchor, &id, &p)?;
        check(db.query_row("SELECT max(position)=? AND EXISTS(SELECT 1 FROM commit_event WHERE project=? AND position=? AND task=?) FROM history WHERE project=?",
   params![pos+1,id,pos+1,task,id],|r|r.get::<_,bool>(0))?)?;
        let mut files = render(&p.name, &p.fields, &p.task);
        if p.document {
            files.extend(documents::render(&files, p.fields.len())?);
        }
        test(&files["app/tests.js"])?;
        git::publish(&p.path, &p.base, &task, created, files)
    };
    let oid = match run() {
        Ok(oid) => oid,
        Err(_) => {
            record(db,&id,&task,"blocked","Local checks did not finish. Inspect the saved request, repository and task branch before continuing. Nothing was published.")?;
            return Ok(true);
        }
    };
    let tx = db.transaction()?;
    check(tx.execute("UPDATE commit_job SET state='committed',oid=? WHERE task=? AND state='collection_pending'",params![oid,task])?==1)?;
    log(&tx,&id,&task,"instance",&format!("Four local checks passed for card fields, edits, search and persistence. Committed app/index.html, tests, setup and specifications on atomos-{task}. Commit {oid}. Browser acceptance pending. No external publication."))?;
    history::commit(tx)?;
    Ok(true)
}

const DEPENDENCIES: [&str; 4] = ["[]", "[1]", "[1,2]", "[2]"];

// Source data is reconstructed from the assignment. Never preview the checkout,
// select a client path or trust HTML just because it appears on a task branch.
pub(crate) struct Bundle {
    pub task: String,
    pub files: BTreeMap<String, String>,
    pub checks: Vec<Value>,
    pub scope: String,
}

pub(super) fn original(db: &Connection, id: &str) -> Result<Option<(String, String, i64)>> {
    if !workspace::exists(db, "collection_step")? {
        return Ok(None);
    }
    Ok(db.query_row(
        "SELECT j.oid,j.task,s.source FROM commit_job j JOIN collection_step s USING(task)
         WHERE j.project=?1 AND j.state='committed' AND s.ordinal=1 AND j.change_key IN ('collection:'||s.source,'collection-files:'||s.source)
         AND j.rowid=(SELECT max(rowid) FROM commit_job WHERE project=?1 AND change_key NOT GLOB 'revision:*')",
        [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
}

pub(super) fn is_document(db: &Connection, task: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT change_key GLOB 'collection-files:*' FROM commit_job WHERE task=?",
        [task],
        |r| r.get(0),
    )?)
}

pub(crate) fn saved(db: &Connection, id: &str) -> Result<Option<(String, String, i64)>> {
    let Some((oid, task, pos)) = original(db, id)? else {
        return Ok(None);
    };
    if let Some((job, state, new_oid)) = revision::job(db, id, &task)? {
        if state == "committed" {
            if let Some((child, state, oid)) = revision::job(db, id, &job)? {
                if state == "committed" {
                    return Ok(Some((oid.ok_or("document")?, child, pos)));
                }
            }
            return Ok(Some((new_oid.ok_or("revision")?, job, pos)));
        }
    }
    Ok(Some((oid, task, pos)))
}

pub(crate) fn checked(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    oid: &str,
) -> Result<Bundle> {
    workspace::member(db, anchor, id)?;
    let (expected, task, pos) = saved(db, id)?.ok_or("missing build")?;
    check(
        expected == oid
            && oid.len() == 40
            && oid.bytes().all(|b| b.is_ascii_hexdigit())
            && task.len() == 64
            && task.bytes().all(|b| b.is_ascii_hexdigit()),
    )?;
    let (parent, origin, _) = original(db, id)?.ok_or("missing original")?;
    let path = root.join(id).join("checkout");
    git::inspect(&path)?;
    let (text, name, checkout) = source(db, id, pos)?;
    check(Path::new(&checkout) == path)?;
    let labels = fields(&text).ok_or("missing fields")?;
    let mut files = render(&name, &labels, &origin);
    let document = is_document(db, &origin)?;
    let mut file_checks = document;
    if document {
        check(task == origin)?;
        files.extend(documents::render(&files, labels.len())?);
    }
    super::readme::add(&path, "unborn", None, &mut files)?;
    if task != origin {
        verify_tree(&path, &origin, &parent, &files)?;
        let (first, state, first_oid) = revision::job(db, id, &origin)?.ok_or("repair")?;
        let first_oid = first_oid.ok_or("repair")?;
        check(state == "committed")?;
        direct_parent(&path, &first_oid, &parent)?;
        let old = replacement(&files, labels.len())?;
        if first == task {
            check(first_oid == oid)?;
            files.extend(old);
        } else {
            let mut prior = files.clone();
            prior.extend(old);
            verify_tree(&path, &first, &first_oid, &prior)?;
            direct_parent(&path, oid, &first_oid)?;
            file_checks = true;
            files.extend(file_repair(&path, &name, &labels, &origin)?);
        }
    }
    verify_tree(&path, &task, oid, &files)?;
    let mut q=db.prepare("SELECT ordinal,source,action,acceptance,dependencies FROM collection_step WHERE task=? ORDER BY ordinal")?;
    let mut rows = q.query([&origin])?;
    let mut checks = vec![];
    for (i, (action, acceptance)) in steps(document).iter().enumerate() {
        let row = rows.next()?.ok_or("missing check")?;
        check(
            row.get::<_, usize>(0)? == i + 1
                && row.get::<_, i64>(1)? == pos
                && row.get::<_, String>(2)? == *action
                && row.get::<_, String>(3)? == *acceptance
                && row.get::<_, String>(4)? == DEPENDENCIES[i],
        )?;
        let current = if i == 3 && file_checks {
            documents::STEP.1
        } else {
            *acceptance
        };
        checks.push(json!({"check":current,"passed":1}));
    }
    check(rows.next()?.is_none())?;
    let scope = digest(&serde_json::to_vec(&(
        "collection-review-v1",
        id,
        oid,
        &task,
        workspace::trash_revision(db, id)?,
    ))?);
    Ok(Bundle {
        task,
        files,
        checks,
        scope,
    })
}

fn direct_parent(path: &Path, oid: &str, parent: &str) -> Result<()> {
    check(
        [oid, parent]
            .iter()
            .all(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())),
    )?;
    let actual = repository::output(
        path,
        &[
            "--no-replace-objects",
            "rev-list",
            "--parents",
            "-n",
            "1",
            oid,
        ],
        Some(84),
    )?;
    check(actual.trim_end() == format!("{oid} {parent}"))
}

pub(super) fn file_repair(
    path: &Path,
    name: &str,
    labels: &[String],
    origin: &str,
) -> Result<BTreeMap<String, String>> {
    let mut all = render(name, labels, origin);
    let mut delta = documents::render(&all, labels.len())?;
    all.extend(delta.clone());
    super::readme::add(path, "unborn", None, &mut all)?;
    delta.insert(
        "README.md".into(),
        all.remove("README.md").ok_or("missing guide")?,
    );
    Ok(delta)
}

fn verify_tree(path: &Path, task: &str, oid: &str, files: &BTreeMap<String, String>) -> Result<()> {
    let reference = format!("refs/heads/atomos-{task}");
    check(
        repository::output(
            &path,
            &[
                "--no-replace-objects",
                "show-ref",
                "--verify",
                "--hash",
                &reference,
            ],
            Some(42),
        )?
        .trim_end()
            == oid,
    )?;
    let names = repository::output(
        &path,
        &["--no-replace-objects", "ls-tree", "-rz", oid],
        Some(4096),
    )?;
    let mut entries = names.split_terminator('\0');
    for (key, body) in files {
        let (mode, name) = entries
            .next()
            .ok_or("missing file")?
            .split_once('\t')
            .ok_or("tree")?;
        check(name == key && mode.starts_with("100644 blob "))?;
        check(
            repository::output(
                &path,
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{oid}:{key}"),
                ],
                Some(body.len()),
            )? == *body,
        )?;
    }
    check(entries.next().is_none())?;
    Ok(())
}

const DURABLE: &str = include_str!("collection/durable.js");
const DURABLE_VIEW: &str = include_str!("collection/durable-view.js");
const REOPEN: &str = include_str!("collection/reopen.js");
pub(super) fn version() -> String {
    digest(
        &serde_json::to_vec(&(HTML, MODEL, VIEW, TESTS, DURABLE, DURABLE_VIEW, REOPEN))
            .expect("renderer strings"),
    )
}

// The legacy renderer remains byte-identical for old receipts. Extend the
// trusted program, never the contents of a user-controlled checkout.
pub(super) fn replacement(
    original: &BTreeMap<String, String>,
    width: usize,
) -> Result<BTreeMap<String, String>> {
    let mut delta = BTreeMap::new();
    let (display, _) = VIEW
        .split_once("function save(values)")
        .ok_or("view boundary")?;
    let before = original["app/index.html"]
        .strip_suffix(&format!("{VIEW}\n</script>\n</html>\n"))
        .ok_or("unknown renderer")?;
    delta.insert(
        "app/index.html".into(),
        format!("{before}{DURABLE}\n{display}{DURABLE_VIEW}\n</script>\n</html>\n"),
    );
    delta.insert("app/tests.js".into(),format!("{MODEL}\n{DURABLE}\n{TESTS}\n{REOPEN}\nexercise({width});\nreopen({width},true).catch(()=>process.exitCode=1);\n"));
    delta.insert("app/README.md".into(), format!("{}\n## Saved cards\n\nThis version uses IndexedDB. On first use it copies valid cards from the original browser key when available. Keep the original file and profile. Data missing from both stores cannot be recovered here. Clearing site data can erase cards.\n\nWait for the saved message. Close the tab and reopen the same file. Check the edited card and confirm the removed card stays gone. Repeat after restarting the browser. The private preview discards samples. The Node suite simulates storage failures and cannot certify a browser.\n",original["app/README.md"]));
    Ok(delta)
}

pub(super) fn reproduce(width: usize) -> Result<()> {
    test(&format!("{MODEL}\n{TESTS}\n{REOPEN}\nexercise({width});\nreopen({width},false).catch(()=>process.exitCode=1);"))
}
