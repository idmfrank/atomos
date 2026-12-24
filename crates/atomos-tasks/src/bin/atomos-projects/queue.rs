//! Project read model. Keep planned steps distinct from whole-build evidence.
use super::*;

pub(super) fn read(db: &Connection, id: &str, offset: u32) -> Result<Value> {
    const PAGE: u32 = 16;
    check(offset % PAGE == 0 && offset <= i32::MAX as u32)?;
    // All fragments are fixed. A catalog may predate any optional capability.
    let mut sources = vec![
        "SELECT 'job' kind,a.state state,json_extract(a.job,'$.operation') label,
         a.rowid seq,NULL plan,NULL ordinal,NULL acceptance,NULL deps
         FROM assignment a JOIN workspace_job USING(project,token) WHERE a.project=?1",
    ];
    if workspace::exists(db, "commit_job")? {
        sources.push(
            "SELECT 'build',state,'build',rowid,
         CASE WHEN change_key GLOB 'application:*' OR change_key GLOB 'records:*' OR change_key GLOB 'program:*' OR change_key GLOB 'conversation:*'
         THEN substr(change_key,instr(change_key,':')+1) END,NULL,NULL,NULL
         FROM commit_job WHERE project=?1",
        );
    }
    if workspace::exists(db, "github_delivery")? {
        sources.push(
            "SELECT 'delivery',state,'github',rowid,NULL,NULL,NULL,NULL
         FROM github_delivery WHERE project=?1 AND state!='assigned'",
        );
    }
    if workspace::exists(db, "planner_claim")? {
        sources.push(
            "SELECT 'planning',state,'planning',rowid,NULL,NULL,NULL,NULL
         FROM planner_claim WHERE project=?1 AND state IN ('sending','paused','unknown','invalid')",
        );
    }
    if workspace::exists(db, "planned_task")? {
        sources.push(if workspace::exists(db, "preview_check")? {
            "SELECT 'step',CASE WHEN c.passed IS NULL THEN t.state ELSE 'checked' END,
             t.action,t.source,CAST(t.source AS TEXT),t.ordinal,t.acceptance,t.dependencies
             FROM planned_task t LEFT JOIN preview_check c USING(project,source,ordinal)
             WHERE t.project=?1"
        } else {
            "SELECT 'step',state,action,source,CAST(source AS TEXT),ordinal,acceptance,dependencies
             FROM planned_task WHERE project=?1"
        });
    }
    let sql = format!(
        "SELECT * FROM ({}) ORDER BY CASE
        WHEN state IN ('running','claimed','sending','publishing','rehearsing','candidate') THEN 0
        WHEN state='queued' THEN 1 WHEN state IN ('waiting','paused','tool_missing') THEN 2
        WHEN kind='step' THEN 3 ELSE 4 END, seq DESC,kind,ordinal LIMIT ?2 OFFSET ?3",
        sources.join(" UNION ALL ")
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![id, PAGE + 1, offset])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let mut item = json!({"kind":row.get::<_,String>(0)?,"state":row.get::<_,String>(1)?,
            "label":row.get::<_,String>(2)?,"plan":row.get::<_,Option<String>>(4)?});
        if let Some(n) = row.get::<_, Option<i64>>(5)? {
            item["number"] = json!(n);
            item["check"] = json!(row.get::<_, String>(6)?);
            item["after"] = json!(serde_json::from_str::<Vec<usize>>(
                &row.get::<_, String>(7)?
            )?);
        }
        items.push(item);
    }
    let more = items.len() > PAGE as usize;
    items.truncate(PAGE as usize);
    Ok(json!({"items":items,"more":more}))
}
