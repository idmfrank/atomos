//! A task is addressed by the same (project, plan, number) as the progress panel.
//! Before planning, use the request position and number 1.
use super::*;

const SCHEMA:&str="CREATE TABLE IF NOT EXISTS mcp_cancellation(
 project TEXT NOT NULL,source INTEGER NOT NULL,sender TEXT NOT NULL,
 token TEXT NOT NULL UNIQUE,intent TEXT NOT NULL,stage TEXT NOT NULL CHECK(stage IN ('request','queue')),
 finished INTEGER NOT NULL,PRIMARY KEY(project,source),
 FOREIGN KEY(project,source) REFERENCES mcp_submission(project,position)) STRICT;";

pub(super) fn previous(db: &Connection, token: &str) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "mcp_cancellation")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT sender,intent FROM mcp_cancellation WHERE token=?",
            [token],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn eligible(
    db: &Connection,
    id: &str,
    pos: i64,
    sender: &str,
    state: &str,
) -> Result<Option<&'static str>> {
    if !matches!(state, "requested" | "queued")
        || !workspace::exists(db, "mcp_submission")?
        || dialog::describe(db, id)?["phase"] != "closed"
    {
        return Ok(None);
    }
    if !db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_submission m JOIN message_event e USING(project,position,token)
 JOIN planning_turn USING(project,position) WHERE m.project=? AND m.position=? AND m.sender=? AND e.body IS NOT NULL AND e.revision=1)",
 params![id,pos,sender],|r|r.get::<_,bool>(0))?{return Ok(None);}
    if state == "queued" {
        if crate::hosted::enabled(db)? && db.query_row("SELECT EXISTS(SELECT 1 FROM hosted_check WHERE project=? AND source=? AND started IS NOT NULL)",params![id,pos],|r|r.get::<_,bool>(0))?{return Ok(None)}
        if workspace::exists(db,"mcp_approval")? && db.query_row(
    "SELECT EXISTS(SELECT 1 FROM mcp_approval WHERE project=? AND source=? AND sender=? AND effect IN ('overview','repository') AND state='queued' AND finished IS NULL)",
    params![id,pos,sender],|r|r.get::<_,bool>(0))? {return Ok(Some("queue"));}
        return Ok(None);
    }
    for (table, column) in [
        ("planner_claim", "position"),
        ("planner_context", "earlier"),
        ("planning_rehearsal", "position"),
        ("project_plan", "source"),
        ("change_record", "source"),
        ("mcp_decision", "source"),
        ("mcp_cancellation", "source"),
    ] {
        if workspace::exists(db, table)?
            && db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project=? AND {column}=?)"),
                params![id, pos],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(None);
        }
    }
    Ok(Some("request"))
}

// Project only fixed facts from the matching record. Never copy free-form
// evidence, logs, notes or raw acceptance criteria across the socket.
fn evidence(db: &Connection, id: &str, pos: i64, n: u32, state: &str) -> Result<Value> {
    if n == 1 && state == "examples_passed" && workspace::exists(db, "mcp_delegation")? {
        if let Some(proof)=db.query_row("SELECT j.oid,d.passed,d.total,d.pinned,d.units FROM mcp_delegation d
          JOIN commit_job j USING(project,task) WHERE d.project=? AND d.source=? AND j.state='committed'
          AND d.total=d.passed AND d.pinned>=3",params![id,pos],|r|Ok(json!({"kind":"program","commit":r.get::<_,String>(0)?,
           "passed":r.get::<_,u32>(1)?,"total":r.get::<_,u32>(2)?,"pinned":r.get::<_,u32>(3)?,"units":r.get::<_,u32>(4)?}))).optional()?{
            return Ok(proof);
        }
    }
    if state == "cancelled" && workspace::exists(db, "mcp_cancellation")? {
        if let Some((stage, time)) = db
            .query_row(
                "SELECT stage,finished FROM mcp_cancellation WHERE project=? AND source=?",
                params![id, pos],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?
        {
            return Ok(json!({"kind":"cancellation","stage":stage,"finished_s":time}));
        }
    }
    if n == 1 && state == "checked" && crate::hosted::enabled(db)? {
        if let Some(fact)=db.query_row("SELECT c.evidence,a.finished FROM hosted_check c JOIN mcp_approval a USING(project,source) WHERE c.project=? AND c.source=? AND a.state='checked' AND c.evidence IS NOT NULL",params![id,pos],|r|Ok(json!({"kind":"repository","finished_s":r.get::<_,i64>(1)?,"matched":true,"sha256":r.get::<_,String>(0)?}))).optional()?{return Ok(fact)}
    }
    if n == 1 && workspace::exists(db, "mcp_approval")? {
        if let Some((effect,proof,time))=db.query_row("SELECT effect,proof,finished FROM mcp_approval WHERE project=? AND source=? AND state=? AND effect IN ('overview','repository') AND state IN ('checked','failed')",params![id,pos,state],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).optional()? {
       let mut fact=json!({"kind":effect,"finished_s":time,"matched":state=="checked"});
       if state=="checked" {fact["sha256"]=json!(proof);}
       return Ok(fact);
    }
    }
    if state == "checked" && workspace::exists(db, "preview_check")? {
        if let Some((oid, count)) = db
            .query_row(
                "SELECT oid,passed FROM preview_check WHERE project=? AND source=? AND ordinal=?",
                params![id, pos, n],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)),
            )
            .optional()?
        {
            return Ok(json!({"kind":"preview","commit":oid,"checks_passed":count}));
        }
    }
    if workspace::exists(db, "local_step")? {
        if let Some(base)=db.query_row("SELECT base FROM local_step JOIN local_result USING(project,source) WHERE project=? AND source=? AND ordinal=?",params![id,pos,n],|r|r.get::<_,String>(0)).optional()?{
       let mut fact=json!({"kind":"local_step","commit":base});
       if matches!(state,"verified"|"reported") && workspace::exists(db,"local_verification")? {
          let proof:String=db.query_row("SELECT proof FROM local_verification JOIN local_result USING(task) JOIN commit_job USING(task,project) WHERE project=? AND source=? AND state='verified' AND proof IS NOT NULL",params![id,pos],|r|r.get(0))?;
          fact["plan_sha256"]=json!(proof);
       }
       return Ok(fact);
    }
    }
    Ok(Value::Null)
}

pub(super) fn inspect(
    db: &Connection,
    env: &Envelope,
    anchor: &str,
    sender: &str,
    id: &str,
    pos: i64,
    n: u32,
) -> Result<Value> {
    key(id)?;
    check(pos > 0 && n > 0 && active_projects(db, anchor)?.iter().any(|v| v["id"] == id))?;
    let view = work::project_progress(db, id)?;
    let (title, state) = if let Some(t) = view
        .tasks
        .iter()
        .find(|v| v.plan == pos as u64 && v.number == n)
    {
        (&t.title, t.state.as_str())
    } else {
        let request = view
            .requests
            .iter()
            .find(|v| n == 1 && v.position == pos as u64)
            .ok_or("task")?;
        (&request.title, "requested")
    };
    let mut out = json!({"project_id":id,"plan":pos,"number":n,"title":title,"state":state,"cancellable":false});
    if matches!(env.operation, Operation::GetTaskResult { .. }) {
        out["result"] = json!(match state {
            "checked" => "checked",
            "verified" => "verified",
            "failed" => "failed",
            "cancelled" => "cancelled",
            "unsupported" | "reported" => "not_supported",
            "examples_passed" => "examples_only",
            "review_needed" | "retest" | "changes" => "review_required",
            _ => "no_result",
        });
        out["evidence"] = evidence(db, id, pos, n, state)?;
    } else if n == 1 {
        if let Some(stage) = eligible(db, id, pos, sender, state)? {
            let head: i64 = db.query_row(
                "SELECT max(position) FROM history WHERE project=?",
                [id],
                |r| r.get(0),
            )?;
            let stamp = digest(&serde_json::to_vec(&(
                "cancel-v1",
                &env.policy_sha256,
                sender,
                id,
                pos,
                n,
                title,
                stage,
                head,
            ))?);
            out["cancellable"] = json!(true);
            out["review"] = json!(stamp);
        }
    }
    Ok(out)
}

pub(super) fn cancel(
    db: &mut Connection,
    env: &Envelope,
    anchor: &str,
    sender: &str,
    token: &str,
    prior: Option<(String, String)>,
    permit: impl Fn() -> Result<()>,
) -> Result<Value> {
    let Operation::CancelTask {
        project_id: id,
        project_name,
        plan: pos,
        number,
        review,
    } = &env.operation
    else {
        return Err("operation".into());
    };
    key(id)?;
    label(project_name)?;
    check(
        *number == 1
            && active_projects(db, anchor)?
                .iter()
                .any(|v| v["id"] == *id && v["name"] == *project_name),
    )?;
    let intent = digest(&serde_json::to_vec(&env.operation)?);
    let tx = db.transaction()?;
    let view = inspect(&tx, env, anchor, sender, id, *pos, *number)?;
    if let Some((who, old)) = prior {
        check(who == sender && old == intent && view["state"] == "cancelled")?;
    } else {
        check(view["cancellable"] == true && view["review"] == *review)?;
        tx.execute_batch(SCHEMA)?;
        let stage = if view["state"] == "requested" {
            check(
                tx.execute(
                    "DELETE FROM planning_turn WHERE project=? AND position=?",
                    params![id, pos],
                )? == 1,
            )?;
            "request"
        } else {
            check(tx.execute("UPDATE mcp_approval SET state='cancelled',finished=unixepoch() WHERE project=? AND source=? AND sender=? AND state='queued' AND finished IS NULL",params![id,pos,sender])?==1)?;
            "queue"
        };
        tx.execute(
            "INSERT INTO mcp_cancellation VALUES(?,?,?,?,?,?,unixepoch())",
            params![id, pos, sender, token, intent, stage],
        )?;
        let after = work::project_progress(&tx, id)?;
        check(
            after
                .tasks
                .iter()
                .any(|t| t.plan == *pos as u64 && t.number == 1 && t.state == "cancelled")
                && serde_json::to_vec(&after)?.len() < progress::READ_LIMIT,
        )?;
        permit()?;
        history::commit(tx)?;
    }
    Ok(
        json!({"project_id":id,"request_id":env.request_id,"plan":pos,"number":number,"state":"cancelled"}),
    )
}
