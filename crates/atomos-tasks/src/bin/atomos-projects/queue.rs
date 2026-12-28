//! Project read model. Keep planned steps distinct from whole-build evidence.
use super::*;

// Side table keeps existing catalog rows readable without synthesizing dates.
pub(super) fn stamp(db: &Connection, id: &str, kind: &str, key: &str) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS queue_created(
       project TEXT NOT NULL REFERENCES project(id),kind TEXT NOT NULL,reference TEXT NOT NULL,
       seconds INTEGER NOT NULL,PRIMARY KEY(project,kind,reference)) STRICT;",
    )?;
    db.execute(
        "INSERT OR IGNORE INTO queue_created VALUES(?,?,?,unixepoch())",
        params![id, kind, key],
    )?;
    Ok(())
}

pub(super) fn read(db: &Connection, id: &str, offset: u32) -> Result<Value> {
    const PAGE: u32 = 16;
    check(offset % PAGE == 0 && offset <= i32::MAX as u32)?;
    // All fragments are fixed. A catalog may predate any optional capability.
    let mut sources = vec![
        "SELECT 'job' kind,a.state state,json_extract(a.job,'$.operation') label,
         a.rowid seq,NULL plan,NULL ordinal,NULL acceptance,NULL deps,
         (SELECT h.recorded_s FROM assignment_event e JOIN history h USING(project,position)
          WHERE e.project=a.project AND e.token=a.token ORDER BY e.position LIMIT 1) created,
         a.token reference
         FROM assignment a JOIN workspace_job USING(project,token) WHERE a.project=?1",
    ];
    if workspace::exists(db, "commit_job")? {
        sources.push(
            "SELECT 'build',CASE WHEN state IN ('collection_pending','revision_pending') THEN 'queued' ELSE state END,CASE WHEN change_key GLOB 'revision:*' OR change_key GLOB 'update:*' THEN 'revision' ELSE 'build' END,rowid,
         CASE WHEN change_key GLOB 'application:*' OR change_key GLOB 'records:*' OR change_key GLOB 'program:*' OR change_key GLOB 'conversation:*' OR change_key GLOB 'utility:*'
         THEN substr(change_key,instr(change_key,':')+1) END,NULL,NULL,NULL,created,task
         FROM commit_job WHERE project=?1",
        );
    }
    if workspace::exists(db, "collection_step")? {
        sources.push("SELECT 'step',CASE j.state WHEN 'committed' THEN 'checked' WHEN 'collection_pending' THEN 'queued' ELSE j.state END,
        s.action,s.source,CAST(s.source AS TEXT),s.ordinal,s.acceptance,s.dependencies,j.created,'collection:'||j.task FROM collection_step s JOIN commit_job j USING(task) WHERE j.project=?1");
    }
    if workspace::exists(db, "github_delivery")? {
        sources.push(
            "SELECT 'delivery',state,'github',rowid,NULL,NULL,NULL,NULL,NULL,task
         FROM github_delivery WHERE project=?1 AND state!='assigned'",
        );
    }
    if workspace::exists(db, "planner_claim")? {
        sources.push(
            "SELECT 'planning',state,'planning',rowid,NULL,NULL,NULL,NULL,NULL,task
         FROM planner_claim WHERE project=?1 AND state IN ('sending','paused','unknown','invalid')",
        );
    }
    if workspace::exists(db, "planned_task")? {
        sources.push(if workspace::exists(db, "preview_check")? {
            "SELECT 'step',CASE WHEN c.passed IS NULL THEN t.state ELSE 'checked' END,
             t.action,t.source,CAST(t.source AS TEXT),t.ordinal,t.acceptance,t.dependencies,NULL,CAST(t.source AS TEXT)
             FROM planned_task t LEFT JOIN preview_check c USING(project,source,ordinal)
             WHERE t.project=?1"
        } else {
            "SELECT 'step',state,action,source,CAST(source AS TEXT),ordinal,acceptance,dependencies,NULL,CAST(source AS TEXT)
             FROM planned_task WHERE project=?1"
        });
    }
    // Accepted task requests are visible before a plan exists. Keep them out
    // of the executable queue and the count of checked plan steps.
    let mut inbox = String::new();
    if workspace::exists(db, "inbox_draft")? {
        inbox.push_str("SELECT 'inbox','requested','Inbox #'||d.number||' · '||
          substr(d.body,1,min(240,instr(d.body||char(10),char(10))-1)),e.position,
          NULL,NULL,NULL,NULL,d.created,d.receipt
          FROM inbox_draft d JOIN message_event e ON e.project=d.target AND e.token=substr(d.receipt,33)
          WHERE d.target=?1 AND d.name IS NULL AND d.state='accepted'
          AND e.revision=1 AND e.body IS NOT NULL
          AND NOT EXISTS(SELECT 1 FROM message_event v WHERE v.project=e.project
            AND v.target=e.position AND v.revision>1)");
        if workspace::exists(db, "planned_task")? {
            inbox.push_str(" AND NOT EXISTS(SELECT 1 FROM planned_task t WHERE t.project=e.project AND t.source=e.position)");
        }
        if workspace::exists(db, "commit_job")? {
            inbox.push_str(
                " AND NOT EXISTS(SELECT 1 FROM commit_job j WHERE j.project=e.project
                AND j.change_key IN ('collection:'||e.position,'collection-files:'||e.position,
                'utility:'||e.position,'conversation:'||e.position,'program:'||e.position,
                'application:'||e.position,'records:'||e.position))",
            );
        }
        sources.push(&inbox);
    }
    // Match the original, unedited message only. Never retain a second
    // copy of its title or details after a correction or forget operation.
    let mut request = String::new();
    if workspace::exists(db, "mcp_submission")? {
        request.push_str(
            "SELECT 'request','requested',substr(e.body,1,instr(e.body||char(10),char(10))-1),
         e.position,NULL,NULL,NULL,NULL,h.recorded_s,m.token
         FROM mcp_submission m JOIN message_event e USING(project,position)
         JOIN history h USING(project,position)
         WHERE m.project=?1 AND e.token=m.token AND e.revision=1 AND e.body IS NOT NULL",
        );
        if workspace::exists(db, "planned_task")? {
            request.push_str(" AND NOT EXISTS(SELECT 1 FROM planned_task t WHERE t.project=e.project AND t.source=e.position)");
        }
        if workspace::exists(db, "commit_job")? {
            request.push_str(
                " AND NOT EXISTS(SELECT 1 FROM commit_job j WHERE j.project=e.project
                AND j.change_key IN ('collection:'||e.position,'collection-files:'||e.position,
                'utility:'||e.position,'conversation:'||e.position,'program:'||e.position,
                'application:'||e.position,'records:'||e.position))",
            );
        }
        if workspace::exists(db, "mcp_cancellation")? {
            request.push_str(" AND NOT EXISTS(SELECT 1 FROM mcp_cancellation c WHERE c.project=e.project AND c.source=e.position)");
            // Keep withdrawn requests distinct from successful work. A queued
            // check already has a planned_task row and retains that title.
            sources.push("SELECT 'step','cancelled',substr(e.body,1,instr(e.body||char(10),char(10))-1),
              e.position,CAST(e.position AS TEXT),1,'Cancelled before planning','[]',h.recorded_s,m.token
              FROM mcp_submission m JOIN message_event e USING(project,position,token)
              JOIN history h USING(project,position) JOIN mcp_cancellation c ON c.project=m.project AND c.source=m.position
              WHERE m.project=?1 AND c.stage='request' AND e.revision=1 AND e.body IS NOT NULL");
        }
        sources.push(&request);
    }
    let stamped = if workspace::exists(db, "queue_created")? {
        "coalesce(q.created,(SELECT seconds FROM queue_created c WHERE c.project=?1 AND c.kind=q.kind AND c.reference=q.reference))"
    } else {
        "q.created"
    };
    let sql = format!(
        "SELECT q.*,{stamped} FROM ({}) q ORDER BY CASE
        WHEN state IN ('running','claimed','sending','publishing','rehearsing','candidate','checking','merging','checking_default') THEN 0
        WHEN state IN ('queued','merge_queued') THEN 1 WHEN state IN ('waiting','paused','tool_missing','requested') THEN 2
        WHEN kind='step' THEN 3 ELSE 4 END, seq DESC,kind,ordinal LIMIT ?2 OFFSET ?3",
        sources.join(" UNION ALL ")
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![id, PAGE + 1, offset])?;
    let revision = implementation::commit::revision::status(db, id)?;
    // A passing utility suite covers only the saved machine-readable checks.
    // Prose requirements still need independent acceptance.
    let tested: Option<String> = if workspace::exists(db, "commit_job")?
        && workspace::exists(db, "utility_claim")?
    {
        db.query_row("SELECT CAST(c.position AS TEXT) FROM utility_claim c JOIN commit_job j USING(project,task)
         WHERE c.project=? AND j.state='committed' AND c.state='committed' AND j.change_key='utility:'||c.position
         ORDER BY j.rowid DESC LIMIT 1",[id],|r|r.get(0)).optional()?
    } else {
        None
    };
    let mut items = Vec::new();
    let verified = workspace::exists(db, "local_verification")?;
    while let Some(row) = rows.next()? {
        let mut item = json!({"kind":row.get::<_,String>(0)?,"state":row.get::<_,String>(1)?,
            "label":row.get::<_,String>(2)?,"plan":row.get::<_,Option<String>>(4)?});
        if item["kind"] == "request" {
            item["position"] = json!(row.get::<_, i64>(3)?);
        }
        if let Some(n) = row.get::<_, Option<i64>>(5)? {
            item["number"] = json!(n);
            item["check"] = json!(row.get::<_, String>(6)?);
            if tested.is_some()
                && item["plan"].as_str() == tested.as_deref()
                && item["state"] == "planned"
            {
                item["state"] = json!(if item["check"]
                    .as_str()
                    .is_some_and(|v| v.starts_with("Examples "))
                {
                    "examples_passed"
                } else {
                    "review_needed"
                });
            }
            if item["state"] == "planned" && workspace::exists(db, "local_step")? {
                if let Some((state,note))=db.query_row("SELECT state,evidence FROM local_step WHERE project=? AND source=? AND ordinal=?",
                    params![id,row.get::<_,i64>(3)?,n],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?{
                    let proof=if verified {
                        db.query_row("SELECT note FROM local_verification JOIN local_result USING(task)
                        JOIN commit_job USING(task,project) WHERE project=? AND source=? AND proof IS NOT NULL AND state='verified'",
                            params![id,row.get::<_,i64>(3)?],|r|r.get::<_,String>(0)).optional()?
                    }else{None};
                    match (state.as_str(),proof){
                        ("review_needed",Some(summary))=>{
                            item["state"]=json!("verified");
                            item["evidence"]=json!(summary);
                        }
                        ("unsupported",Some(_))=>{
                            item["state"]=json!("reported");
                            item["evidence"]=json!(note);
                        }
                        _=>{
                            item["state"]=json!(state);
                            item["evidence"]=json!(note);
                        }
                    }
                }
            }
            if item["kind"] == "step" && item["state"] == "planned" {
                if let Some((_, state)) =
                    assisted::clarification::delegated::approval(db, id, row.get(3)?)?
                {
                    item["state"] = json!(state);
                    if state == "planned" && workspace::exists(db, "mcp_delegation")? {
                        if let Some((task,phase))=db.query_row(
                           "SELECT task,CASE WHEN taken IS NULL AND deadline>unixepoch() THEN 'queued'
                            WHEN taken IS NOT NULL AND taken+300>unixepoch() THEN 'running' ELSE 'held' END
                            FROM mcp_delegation WHERE project=? AND source=?",params![id,row.get::<_,i64>(3)?],
                            |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?{
                            item["state"]=json!(phase);
                            if workspace::exists(db,"utility_claim")? {
                                if let Some(s)=db.query_row("SELECT state FROM utility_claim WHERE project=? AND task=?",params![id,task],|r|r.get::<_,String>(0)).optional()?{
                                    item["state"]=json!(s);
                                }
                            }
                        }
                    }
                }
            }
            item["after"] = json!(serde_json::from_str::<Vec<usize>>(
                &row.get::<_, String>(7)?
            )?);
        }
        if item["kind"] == "step"
            && item["state"] == "checked"
            && row.get::<_, String>(9)?.starts_with("collection:")
        {
            if let Some(rev) = &revision {
                if rev["document"] == true
                    && item["number"] == 4
                    && matches!(
                        rev["state"].as_str(),
                        Some("accepted" | "retest" | "needs_planner")
                    )
                {
                    let (label, check) = implementation::commit::collection::FILE_STEP;
                    item["label"] = json!(label);
                    item["check"] = json!(check);
                }
                if rev["task"] == item["number"] && rev["state"] != "accepted" {
                    item["state"] = json!(match rev["state"].as_str() {
                        Some("retest") => "retest",
                        Some("queued") => "queued",
                        _ => "changes",
                    });
                }
            }
        }
        item["created_s"] = json!(row.get::<_, Option<i64>>(10)?);
        items.push(item);
    }
    let more = items.len() > PAGE as usize;
    items.truncate(PAGE as usize);
    Ok(json!({"items":items,"more":more}))
}
