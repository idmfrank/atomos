//! A second, local-only pass. Older assignments retain their original evidence.
//! Never trust a job state, model answer or a generated paragraph as proof.
use super::{
    assignment, check, digest, history, log, select, space, tools, workspace, Connection,
    OptionalExtension, Path, Result,
};
use rusqlite::params;
use tools::Op;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS local_verification(
 task TEXT PRIMARY KEY REFERENCES local_result(task),
 proof TEXT, finding INTEGER NOT NULL, note TEXT NOT NULL,
 CHECK(proof IS NOT NULL OR finding=0)) STRICT;";

struct Proof {
    hash: String,
    finding: bool,
    note: String,
}

// Only the original request can set an alternative acceptance criterion.
// The generated plan, action names and proposed checks are not authority.
fn permits_finding(request: &str) -> bool {
    let mut alternative = false;
    for line in request.lines() {
        let lower = line.trim().to_ascii_lowercase();
        let Some(criterion) = lower.strip_prefix("check: ") else {
            continue;
        };
        if ![
            "save",
            "reopen",
            "persist",
            "storage",
            "restart",
            "unsupported",
        ]
        .iter()
        .any(|s| criterion.contains(s))
        {
            continue;
        }
        let Some((goal, fallback)) = criterion.trim_end_matches('.').split_once(" or ") else {
            return false;
        };
        if alternative || !goal.contains("reopen") || !goal.contains("survive") {
            return false;
        }
        // Accept only an affirmative reporting alternative. A suggestion to
        // investigate, a negation or an additional obligation is ambiguous.
        let terms = fallback
            .split_whitespace()
            .filter(|w| {
                !matches!(
                    *w,
                    "a" | "an"
                        | "the"
                        | "is"
                        | "with"
                        | "result"
                        | "behavior"
                        | "outcome"
                        | "flow"
                        | "as"
                )
            })
            .collect::<Vec<_>>();
        let terms = terms.strip_prefix(&["failure", "or"]).unwrap_or(&terms);
        alternative = matches!(
            terms,
            ["unsupported", "documented" | "reported", "evidence"]
                | ["document" | "report", "unsupported", "evidence"]
        );
        if !alternative {
            return false;
        }
    }
    alternative
}

fn verify(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    task: &str,
) -> Result<Proof> {
    let a = assignment(db, id, source)?;
    let b = select(db, root, anchor, id, source, &a)?;
    check(b.task == task && !b.ops.is_empty() && a.decisions.is_empty())?;
    let (base,tree,guide,request):(String,Option<String>,Option<String>,String)=db.query_row(
        "SELECT r.base,r.tree,r.guide,m.body FROM local_result r JOIN commit_job j USING(project,task)
         JOIN message_event m ON m.project=r.project AND m.position=r.source
         WHERE r.project=?1 AND r.source=?2 AND r.task=?3 AND j.change_key='records:'||r.source
         AND j.state IN ('review_needed','verified') AND j.prompt IS NULL AND j.answer IS NULL AND j.oid IS NULL
         AND EXISTS(SELECT 1 FROM commit_event WHERE project=?1 AND task=?3 AND actor='owner')
         AND EXISTS(SELECT 1 FROM commit_event WHERE project=?1 AND task=?3 AND actor='instance')",
        params![id,source,task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    check(
        base == b.oid
            && request
                .split_whitespace()
                .eq(a.sources.iter().flat_map(|s| s.split_whitespace())),
    )?;
    let rows=db.prepare("SELECT ordinal,state,evidence FROM local_step WHERE project=? AND source=? ORDER BY ordinal")?
        .query_map(params![id,source],|r| Ok((r.get::<_,usize>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    check(rows.len() == b.ops.len())?;
    let facts = tools::inspect(&b.path, &base)?;
    let original = a.sources.join(" ");
    let mut rendered = None;
    let mut staged = None;
    let mut finding = false;
    let mut reported = false;
    let mut audited = false;
    for (i, op) in b.ops.iter().enumerate() {
        let (n, state, note) = &rows[i];
        let (action, _, after) = &a.actions[i];
        check(*n == i + 1 && after.iter().all(|p| *p > 0 && *p <= i))?;
        // Replay pure operations only. No Git writes on this path.
        let (expected, evidence) = tools::execute(
            *op,
            &original,
            action,
            &facts,
            &mut rendered,
            &mut staged,
            |_| tree.clone().ok_or_else(|| "missing private tree".into()),
        )?;
        check(state == expected && note == &evidence)?;
        match (expected, op) {
            ("unsupported", Op::Persistence) => {
                check(!finding && permits_finding(&request))?;
                finding = true;
            }
            ("review_needed", Op::Report) if finding => reported = true,
            ("checked", Op::CheckReport) if reported => audited = true,
            ("review_needed", Op::Specifications | Op::Guide | Op::Audit) => (),
            (
                "checked",
                Op::Inventory | Op::FileCheck | Op::Baseline | Op::Compare | Op::Criteria,
            ) => (),
            _ => return Err("unresolved requirement".into()),
        }
    }
    check(rendered == guide && staged == tree && (!finding || audited))?;
    let detail = if let (Some(doc), Some(oid)) = (&guide, &tree) {
        let project: String = db.query_row("SELECT name FROM project WHERE id=?", [id], |row| {
            row.get(0)
        })?;
        tools::review::scope(&a, &b.ops, finding, &project)?;
        facts.verify_guide(&b.path, oid, doc, finding)?
    } else {
        check(b.ops.iter().all(|op| *op == Op::FileCheck))?;
        for source in &a.sources {
            let lower = source.trim_end_matches('.').to_ascii_lowercase();
            let names = tools::filenames(source);
            check(!names.is_empty() && names.iter().all(|s| facts.tracked(s)))?;
            check(lower.split_whitespace().all(|w| {
                names
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(w.trim_matches([',', '`', '"'])))
                    || matches!(
                        w,
                        "check"
                            | "that"
                            | "and"
                            | "verify"
                            | "confirm"
                            | "ensure"
                            | "is"
                            | "are"
                            | "tracked"
                            | "present"
                            | "exist"
                            | "exists"
                    )
            }))?;
        }
        "Every requested file is present in the pinned Git tree.".into()
    };
    let hash = digest(&serde_json::to_vec(&(
        "local-proof-v1",
        task,
        &base,
        &tree,
        &guide,
        &rows,
        &request,
        &detail,
        finding,
    ))?);
    check(select(db, root, anchor, id, source, &assignment(db, id, source)?)?.task == task)?;
    Ok(Proof {
        hash,
        finding,
        note: detail,
    })
}

// Recheck the current assignment and bytes before exposing a completion
// to the inbox adapter. Its installation cutoff and remote checks still apply.
pub(crate) fn current(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
) -> Result<bool> {
    if !workspace::exists(db, "local_verification")? {
        return Ok(false);
    }
    let saved=db.query_row("SELECT task,proof,finding,note FROM local_verification JOIN local_result USING(task)
     JOIN commit_job USING(task,project) WHERE project=? AND source=? AND state='verified' AND proof IS NOT NULL",
        params![id,source],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,bool>(2)?,r.get::<_,String>(3)?))).optional()?;
    let Some((task, hash, finding, note)) = saved else {
        return Ok(false);
    };
    let proof = verify(db, root, anchor, id, source, &task)?;
    Ok(proof.hash == hash && proof.finding == finding && proof.note == note)
}

pub(in crate::work) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "local_result")? {
        return Ok(false);
    }
    if !workspace::exists(db, "local_verification")? {
        db.execute_batch(SCHEMA)?;
    }
    let mut sql=String::from("SELECT project,source,task FROM local_result r JOIN commit_job USING(task,project)
       WHERE state='review_needed' AND NOT EXISTS(SELECT 1 FROM local_verification v WHERE v.task=r.task)");
    if workspace::exists(db, "workspace_trash")? {
        sql.push_str(" AND NOT EXISTS(SELECT 1 FROM workspace_trash t WHERE t.project=r.project AND t.revision%2=1)");
    }
    if workspace::exists(db, "workspace_member")? {
        sql.push_str(" AND (r.project=?1 OR EXISTS(SELECT 1 FROM workspace_member w WHERE w.anchor=?1 AND w.project=r.project))");
    } else {
        sql.push_str(" AND r.project=?1");
    }
    sql.push_str(" ORDER BY r.rowid LIMIT 1");
    let Some((id, source, task)) = db
        .query_row(&sql, [anchor], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .optional()?
    else {
        return Ok(false);
    };
    workspace::member(db, anchor, &id)?;
    space(root)?;
    let (hash,finding,note)=match verify(db,root,anchor,&id,source,&task){
        Ok(p)=>(Some(p.hash),p.finding,p.note),
        Err(_)=>(None,false,"I could not independently verify every requested outcome. Review the original evidence and current files. No automatic retry.".into()),
    };
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO local_verification VALUES(?,?,?,?)",
        params![task, hash, finding, note],
    )?;
    let title = if hash.is_some() {
        check(tx.execute("UPDATE commit_job SET state='verified' WHERE task=? AND project=? AND state='review_needed'",params![task,id])?==1)?;
        "Local request complete"
    } else {
        "Review still needed"
    };
    log(
        &tx,
        &id,
        &task,
        "instance",
        &format!("Plan {source} · {title}. {note} No model request, commit or push."),
    )?;
    history::commit(tx)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::permits_finding;

    #[test]
    fn requires_explicit_alternative_in_original_check() {
        let goal = "Check: Saved data survives reopening";
        let alternative = format!("{goal} or report unsupported flow with evidence.");
        assert!(permits_finding(&alternative));
        for other in [
            format!("{goal}."),
            format!("{goal} or report unsupported flow."),
            format!("{goal} or an unsupported flow is not documented with evidence."),
            format!("{goal} or report unsupported flow with evidence and publish."),
            format!("{alternative}\n{goal}."),
            alternative.replace("Check:", "Task:"),
        ] {
            assert!(!permits_finding(&other));
        }
    }
}
