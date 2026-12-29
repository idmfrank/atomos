//! Enrolled MCP planning shares the workspace's proposal, reply and task rows.
//! A saved backlog is distinct from a worker assignment. The only automatic
//! assignments here are fixed, non-mutating checks in a fresh catalog session.
use super::*;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

const OVERVIEW: &str = "Reopen the local project and verify its private overview and project name.";
const REPOSITORY: &str =
    "Reopen the local project and verify its registered Git repository binding.";

pub(crate) fn approval(db: &Connection, id: &str, pos: i64) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "mcp_approval")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT sender,state FROM mcp_approval WHERE project=? AND source=?",
            params![id, pos],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn overview(root: &Path, id: &str, name: &str) -> Result<String> {
    crate::key(id)?;
    let dir = root.join(id);
    let meta = dir.symlink_metadata()?;
    let uid = rustix::process::geteuid().as_raw();
    check(meta.is_dir() && meta.uid() == uid && meta.mode() & 0o077 == 0)?;
    let f = std::fs::File::options()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(dir.join("README.md"))?;
    let m = f.metadata()?;
    check(
        m.is_file()
            && m.uid() == uid
            && m.nlink() == 1
            && m.mode() & 0o077 == 0
            && m.len() <= 65536,
    )?;
    let mut body = String::new();
    f.take(65537).read_to_string(&mut body)?;
    check(
        body.len() == m.len() as usize
            && body.starts_with(&format!("# Project overview\n\n    {name}\n")),
    )?;
    Ok(digest(body.as_bytes()))
}

pub(crate) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "mcp_approval")? {
        return Ok(false);
    }
    let tx = db.transaction()?;
    let exclusion = if crate::hosted::enabled(&tx)? {
        "AND NOT EXISTS(SELECT 1 FROM hosted_check c WHERE c.project=mcp_approval.project AND c.source=mcp_approval.source)"
    } else {
        ""
    };
    let Some((id, pos, effect, proof, saved)) = tx
        .query_row(
            &format!("SELECT project,source,effect,proof,saved FROM mcp_approval WHERE state='queued' {exclusion} ORDER BY rowid LIMIT 1"),
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(false);
    };
    let verify = || -> Result<()> {
        workspace::member(&tx, anchor, &id)?;
        check(workspace::trash_revision(&tx, &id)? == 0)?;
        let info = crate::open(&tx, &id)?;
        let a = assignment(&tx, &id, pos)?;
        check(
            a.saved == saved
                && a.actions.len() == 1
                && a.decisions.len() == 1
                && a.decisions[0].1 == effect,
        )?;
        match effect.as_str() {
            "overview" => check(
                a.actions[0].1 == OVERVIEW
                    && overview(root, &id, info["name"].as_str().ok_or("project")?)? == proof,
            ),
            "repository" => {
                check(a.actions[0].1 == REPOSITORY && digest(&serde_json::to_vec(&info)?) == proof)
            }
            _ => Err("invalid check".into()),
        }
    };
    let state = if verify().is_ok() {
        "checked"
    } else {
        "failed"
    };
    check(tx.execute("UPDATE mcp_approval SET state=?,finished=unixepoch() WHERE project=? AND source=? AND state='queued'",params![state,id,pos])?==1)?;
    history::commit(tx)?;
    Ok(true)
}

#[cfg(feature = "private-discovery")]
pub(crate) use remote::*;
#[cfg(feature = "private-discovery")]
mod remote {
    use super::*;
    use crate::work::assisted::{plain, resume, worker};

    const DECISIONS: &str = "
CREATE TABLE IF NOT EXISTS mcp_decision(
 token TEXT PRIMARY KEY, intent TEXT NOT NULL, sender TEXT NOT NULL,
 project TEXT NOT NULL, source INTEGER NOT NULL, reply INTEGER,
 review TEXT, issued INTEGER NOT NULL, UNIQUE(project,reply),
 FOREIGN KEY(project,reply) REFERENCES message_event(project,position),
 FOREIGN KEY(project,source) REFERENCES mcp_submission(project,position)
) STRICT;
CREATE TABLE IF NOT EXISTS mcp_approval(
 project TEXT NOT NULL, source INTEGER NOT NULL, sender TEXT NOT NULL, saved TEXT NOT NULL,
 effect TEXT NOT NULL, proof TEXT NOT NULL, state TEXT NOT NULL,finished INTEGER,
 PRIMARY KEY(project,source),
 FOREIGN KEY(project,source) REFERENCES project_plan(project,source) ON DELETE CASCADE
) STRICT;";

    pub(crate) enum Action<'a> {
        Start,
        Answer(&'a str, &'a str),
        Approve(&'a str),
    }
    pub(crate) struct Request<'a> {
        pub id: &'a str,
        pub source: i64,
        pub sender: &'a str,
        pub expires: i64,
        pub policy: &'a str,
        pub token: &'a str,
        pub intent: String,
        pub action: Action<'a>,
    }

    pub(crate) fn choice(title: &str) -> Option<(&'static str, &'static str)> {
        let lower = title.to_ascii_lowercase();
        if !["check ", "verify ", "confirm ", "test "]
            .iter()
            .any(|p| lower.starts_with(p))
        {
            return None;
        }
        if lower.contains("overview") {
            Some(("overview", OVERVIEW))
        } else if lower.contains("repository") || lower.contains("git binding") {
            Some(("repository", REPOSITORY))
        } else {
            None
        }
    }

    fn scope(db: &Connection, id: &str, title: &str) -> Result<Option<(&'static str, String)>> {
        let Some((effect, action)) = choice(title) else {
            return Ok(None);
        };
        if let Some(info) = crate::hosted::identity(db, id)? {
            if effect != "repository" {
                return Ok(None);
            }
            let slug = info["slug"].as_str().ok_or("slug")?;
            let owner = info["owner"].as_str().ok_or("owner")?;
            let tip = info["tip"].as_str().ok_or("tip")?;
            return Ok(Some((
                effect,
                format!("Verify README.md on {owner}/{slug} main at {tip} in a disposable copy."),
            )));
        }
        Ok(Some((effect, action.to_owned())))
    }
    impl Request<'_> {
        fn prepare(&self, tx: &Connection, body: &str) -> Result<()> {
            let (id, pos) = (self.id, self.source);
            tx.execute_batch(SCHEMA)?;
            tx.execute_batch(DECISIONS)?;
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM project_plan WHERE project=? AND source=?)",
                params![id, pos],
                |r| r.get::<_, bool>(0),
            )? {
                return Ok(());
            }
            check(worker::record(tx, id, pos)?.is_none())?;
            check(tx.query_row(
                "SELECT count(*)<128 FROM project_plan WHERE project=?",
                [id],
                |r| r.get(0),
            )?)?;
            let title = body.lines().next().ok_or("title")?;
            let question = match scope(tx,id,title)? {
                Some(("repository",action)) if action!=REPOSITORY=>format!("{action} Reply repository for this read-only fetch or specify a backlog criterion."),
                Some((kind, scope)) => format!("{scope} Reply with {kind} for only this local check, or describe a different acceptance criterion for the backlog."),
                None => "What observable result should count as success for this task? Approval saves a local plan only.".into()
            };
            let plan = json!({
                "objective":title,"questions":[question],"assumptions":[],
                "tasks":[{"source":body,"action":title,
                    "check":"Use the acceptance criterion in the decision.","after":[]}]
            });
            let raw = serde_json::to_string(&plan)?;
            validate(body, &raw)?;
            let binding = digest(&serde_json::to_vec(&("mcp-local-plan-v1", id, pos, &raw))?);
            tx.execute(
                "INSERT INTO project_plan(project,source,binding,receipt,response,input,output)
 VALUES(?,?,?,?,?,0,0)",
                params![id, pos, binding, format!("local:{binding}"), raw],
            )?;
            Ok(())
        }

        fn snapshot(&self, db: &Connection) -> Result<(Thread, Value, String)> {
            let t = load(db, self.id, self.source)?;
            // Only show responses to this sender's own isolated request. No unrelated
            // conversation, joined context, private details or owner responses.
            for (pos, _) in &t.replies {
                check(db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_decision WHERE project=? AND source=? AND reply=? AND sender=?)",
 params![self.id,self.source,pos,self.sender],|r|r.get(0))?)?;
            }
            let effect = if t.input == 0 && t.output == 0 && t.replies.len() == 1 {
                scope(db, self.id, &t.plan.objective)?
                    .filter(|(k, _)| *k == t.replies[0].1)
                    .map(|p| p.0)
                    .unwrap_or("plan_only")
            } else {
                "plan_only"
            };
            let decision = approval(db, self.id, self.source)?;
            // A browser save is never an MCP approval.
            check(t.saved.is_some() == decision.is_some())?;
            let state = if t.saved.is_some() {
                "approved"
            } else if t.replies.len() < t.plan.questions.len() {
                "question"
            } else {
                "review"
            };
            let mut out = json!({"state":state,"effect":effect,"tasks":t.plan.tasks.iter().map(|task|json!({
 "action":task.action,"check":task.check,"after":task.after})).collect::<Vec<_>>(),
 "questions":t.plan.questions,"answers":t.replies.iter().map(|r|&r.1).collect::<Vec<_>>(),
 "assumptions":t.plan.assumptions});
            if state == "question" {
                out["question"] = json!(t.plan.questions[t.replies.len()]);
            }
            if let Some((_, s)) = decision {
                out["work_state"] = json!(s);
            }
            let nonce:String=db.query_row("SELECT token FROM mcp_decision WHERE project=? AND source=? ORDER BY rowid DESC LIMIT 1",params![self.id,self.source],|r|r.get(0))?;
            let target = digest(&serde_json::to_vec(&(
                nonce,
                "mcp-review-v1",
                self.policy,
                self.sender,
                &t.review,
                &out,
            ))?);
            check(serde_json::to_vec(&out)?.len() <= 7000)?;
            Ok((t, out, target))
        }

        fn record(&self, db: &Connection, reply: Option<i64>) -> Result<Value> {
            db.execute(
                "INSERT INTO mcp_decision VALUES(?,?,?,?,?,?,NULL,unixepoch())",
                params![
                    self.token,
                    self.intent,
                    self.sender,
                    self.id,
                    self.source,
                    reply
                ],
            )?;
            let (_, mut out, target) = self.snapshot(db)?;
            if out["state"] != "approved" {
                db.execute(
                    "UPDATE mcp_decision SET review=? WHERE token=?",
                    params![target, self.token],
                )?;
                out["review"] = json!(target);
            }
            let view = crate::work::project_progress(db, self.id)?;
            check(serde_json::to_vec(&view)?.len() + 512 < crate::progress::READ_LIMIT)?;
            Ok(out)
        }

        pub fn apply(
            &self,
            db: &mut Connection,
            root: &Path,
            permit: impl Fn() -> Result<()>,
        ) -> Result<Value> {
            let (id, pos) = (self.id, self.source);
            space(root)?;
            let body:String=db.query_row("SELECT e.body FROM mcp_submission m JOIN message_event e USING(project,position,token)
 WHERE m.project=? AND m.position=? AND m.sender=? AND e.revision=1",params![id,pos,self.sender],|r|r.get(0))?;
            check(resume::source(db, id, pos, &body)? == body)?;
            if workspace::exists(db, "mcp_decision")? {
                let old: Option<String> = db
                    .query_row(
                        "SELECT intent FROM mcp_decision WHERE token=?",
                        [self.token],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(old) = old {
                    check(old == self.intent)?;
                    let (_, mut out, target) = self.snapshot(db)?;
                    let issued:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_decision WHERE token=? AND review=? AND issued BETWEEN unixepoch()-600 AND unixepoch())",params![self.token,target],|r|r.get(0))?;
                    if issued {
                        out["review"] = json!(target);
                    }
                    return Ok(out);
                }
            }
            check(
                crate::work::project_progress(db, id)?
                    .requests
                    .iter()
                    .any(|v| v.position == pos as u64),
            )?;
            if matches!(self.action, Action::Start) {
                let tx = db.transaction()?;
                self.prepare(&tx, &body)?;
                check(tx.query_row(
                    "SELECT count(*)<64 FROM mcp_decision WHERE project=? AND source=?",
                    params![id, pos],
                    |r| r.get(0),
                )?)?;
                let out = self.record(&tx, None)?;
                permit()?;
                history::commit(tx)?;
                return Ok(out);
            }
            let (mut t, view, target) = self.snapshot(db)?;
            check(t.saved.is_none() && db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_decision WHERE project=? AND source=? AND sender=? AND review=? AND issued BETWEEN unixepoch()-600 AND unixepoch())",
 params![id,pos,self.sender,target],|r|r.get(0))?)?;
            match self.action {
                Action::Start => unreachable!(),
                Action::Answer(review, answer) => {
                    check(target == review && view["state"] == "question" && plain(answer))?;
                    let n = t.replies.len();
                    let mut response = None;
                    let r = history::write(
                        db,
                        root,
                        id,
                        head(db, id)?,
                        history::Action::Post {
                            key: self.token.into(),
                            text: answer.into(),
                        },
                        |tx, next| {
                            if t.input == 0 && t.output == 0 {
                                let mut action = t.plan.objective.clone();
                                let criterion = if let Some((_, effect)) =
                                    scope(tx, id, &t.plan.objective)?.filter(|(k, _)| *k == answer)
                                {
                                    action = effect.clone();
                                    effect
                                } else {
                                    answer.to_owned()
                                };
                                t.plan.tasks[0].action = action.to_owned();
                                t.plan.tasks[0].check = criterion.to_owned();
                                let raw = serde_json::to_string(&t.plan)?;
                                validate(&body, &raw)?;
                                check(tx.execute("UPDATE project_plan SET response=? WHERE project=? AND source=? AND saved IS NULL",params![raw,id,pos])?==1)?;
                            }
                            tx.execute(
                                "INSERT INTO plan_reply VALUES(?,?,?,?)",
                                params![id, pos, n, next],
                            )?;
                            response = Some(self.record(tx, Some(next))?);
                            permit()
                        },
                    )?;
                    check(r["state"] == "committed")?;
                    response.ok_or("reply".into())
                }
                Action::Approve(review) => {
                    check(target == review && view["state"] == "review")?;
                    let effect = view["effect"].as_str().ok_or("effect")?;
                    let info = crate::open(db, id)?;
                    let (proof, state) = match effect {
                        "overview" => (
                            overview(root, id, info["name"].as_str().ok_or("name")?)?,
                            "queued",
                        ),
                        "repository" => (digest(&serde_json::to_vec(&info)?), "queued"),
                        "plan_only" => (String::new(), "planned"),
                        _ => return Err("scope".into()),
                    };
                    let tx = db.transaction()?;
                    persist(&tx, id, &t.review, &t.plan)?;
                    tx.execute(
                        "INSERT INTO mcp_approval VALUES(?,?,?,?,?,?,?,NULL)",
                        params![id, pos, self.sender, t.review.target, effect, proof, state],
                    )?;
                    if info["hosted"] == true && effect == "repository" {
                        check(
                            scope(&tx, id, &t.plan.objective)?.ok_or("effect")?.1
                                == t.plan.tasks[0].action,
                        )?;
                        tx.execute("INSERT INTO hosted_check(project,source,proof,grant_hash,deadline) VALUES(?,?,?,?,min(?,unixepoch()+600))",
                            params![id,pos,proof,self.policy,self.expires])?;
                    }
                    let out = self.record(&tx, None)?;
                    permit()?;
                    history::commit(tx)?;
                    Ok(out)
                }
            }
        }
    }
}
