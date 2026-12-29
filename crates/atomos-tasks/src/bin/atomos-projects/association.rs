//! Owner-only metadata admission. GitHub is checked by the trusted operator.
use super::*;

const TABLE: &str = "hosted_association";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    project_id: String,
    project_name: String,
    owner_login: String,
    owner_id: i64,
    repository_slug: String,
    repository_id: i64,
    private: bool,
    default_branch: String,
    main: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    snapshot: Snapshot,
    review: Option<String>,
}

pub(crate) fn available(db: &Connection, id: &str, full: &str) -> Result<()> {
    if workspace::exists(db, TABLE)? {
        check(db.query_row("SELECT NOT EXISTS(SELECT 1 FROM hosted_association WHERE project=? OR full_name=? COLLATE NOCASE)",params![id,full],|r|r.get(0))?)?;
    }
    Ok(())
}

fn legacy(db: &Connection, anchor: &str, id: &str) -> Result<Value> {
    check(hosted::enabled(db)? && workspace::trash_revision(db, id)? == 0)?;
    workspace::member(db, anchor, id)?;
    let project = open(db, id)?;
    check(project["local_origin"] == true)?;
    Ok(project)
}

pub(super) fn status(db: &Connection, anchor: &str, id: &str) -> Result<Value> {
    let project = legacy(db, anchor, id)?;
    let saved = db.query_row(
        "SELECT a.full_name,a.repository_id,a.tip,a.applied_s FROM hosted_association a
       JOIN project p ON p.id=a.project AND p.binding=a.pin AND p.name=a.label
       JOIN hosted_policy h ON h.owner_id=a.owner_id AND h.anchor=? AND h.owner=a.owner
       WHERE a.project=?",
        params![anchor, id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        },
    )?;
    let (owner, slug) = saved.0.split_once('/').ok_or("destination")?;
    Ok(
        json!({"state":"associated","project_id":id,"project_name":project["name"],"owner_login":owner,
      "repository_slug":slug,"repository_id":saved.1,"main":saved.2,"default_branch":"main","private":true,
      "recorded_at":saved.3,"delivery_granted":false}),
    )
}

pub(super) fn run(flag: &str) -> Result<Value> {
    let raw = input::read_frame(4096)?;
    let (_lock, root, mut db, ready) = acquire(false, false, true)?;
    check(ready && hosted::enabled(&db)?)?;
    let (anchor, owner, owner_id, only): (String, String, i64, Option<String>) = db.query_row(
        "SELECT anchor,owner,owner_id,only_slug FROM hosted_policy WHERE singleton=1 AND version=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if flag == "--association-status" {
        return status(&db, &anchor, &serde_json::from_slice::<String>(&raw)?);
    }
    let Request {
        snapshot: s,
        review,
    } = serde_json::from_slice(&raw)?;
    let id = &s.project_id;
    let project = legacy(&db, &anchor, id)?;
    let slug = s
        .project_name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    check(
        s.private
            && s.repository_id > 0
            && s.default_branch == "main"
            && s.owner_login == owner
            && s.owner_id == owner_id
            && owner_id > 0
            && s.project_name == project["name"]
            && hosted::valid_slug(&slug)
            && s.repository_slug == slug
            && only.map_or(true, |v| v == slug)
            && s.main.len() == 40
            && s.main != "0".repeat(40)
            && s.main
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f')),
    )?;
    let full = format!("{owner}/{slug}");
    available(&db, id, &full)?;
    for table in ["github_binding", "github_offer", "inbox_source"] {
        if workspace::exists(&db, table)? {
            let extra = if table == "inbox_source" {
                ""
            } else {
                " OR project=?2"
            };
            let sql=format!("SELECT NOT EXISTS(SELECT 1 FROM {table} WHERE repository=?1 COLLATE NOCASE{extra})");
            let args: Vec<&str> = if extra.is_empty() {
                vec![&full]
            } else {
                vec![&full, id]
            };
            check(db.query_row(&sql, rusqlite::params_from_iter(args), |r| r.get(0))?)?;
        }
    }
    check(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM hosted_request WHERE slug=? OR repository_id=?)",
        params![slug, s.repository_id],
        |r| r.get(0),
    )?)?;
    let (pin, stamp): (String, String) = db.query_row(
        "SELECT binding,stamp FROM project CROSS JOIN history_state WHERE project.id=?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let proof = digest(&serde_json::to_vec(&(
        "legacy-reference-v1",
        &s,
        &pin,
        &project,
        &stamp,
    ))?);
    if flag == "--review-association" {
        check(review.is_none())?;
        return Ok(json!({"snapshot":s,"review":proof,"effect":"metadata_only"}));
    }
    check(flag == "--associate-legacy" && review == Some(proof))?;
    space(&root)?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS hosted_association(
      project TEXT PRIMARY KEY REFERENCES project(id),pin TEXT NOT NULL,label TEXT NOT NULL,
      owner TEXT NOT NULL,owner_id INTEGER NOT NULL,full_name TEXT NOT NULL UNIQUE COLLATE NOCASE,
      repository_id INTEGER NOT NULL UNIQUE,tip TEXT NOT NULL,applied_s INTEGER NOT NULL DEFAULT(unixepoch())
    ) STRICT;
    CREATE TRIGGER IF NOT EXISTS association_reserve BEFORE INSERT ON hosted_request
    WHEN EXISTS(SELECT 1 FROM hosted_association WHERE full_name=(SELECT owner FROM hosted_policy)||'/'||NEW.slug COLLATE NOCASE)
    BEGIN SELECT RAISE(ABORT,'reserved'); END;
    CREATE TRIGGER IF NOT EXISTS association_identity BEFORE UPDATE OF repository_id ON hosted_request
    WHEN EXISTS(SELECT 1 FROM hosted_association WHERE repository_id=NEW.repository_id)
    BEGIN SELECT RAISE(ABORT,'reserved'); END;")?;
    check(tx.execute("INSERT INTO hosted_association(project,pin,label,owner,owner_id,full_name,repository_id,tip)
      VALUES(?,?,?,?,?,?,?,?)",params![id,pin,s.project_name,owner,owner_id,full,s.repository_id,s.main])?==1)?;
    history::commit(tx)?;
    status(&db, &anchor, id)
}
