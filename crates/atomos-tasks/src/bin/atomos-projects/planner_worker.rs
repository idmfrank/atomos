//! Private planner worker. Recompute the exact selection for every operation.
//! A claim survives interruption. It never authorizes an implementation.
use super::*;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::work) enum Action {
    Next,
    Disclosure {
        task: String,
    },
    Authorize {
        task: String,
        serial: i64,
        simulated: bool,
    },
    Recheck {
        task: String,
        serial: i64,
        simulated: bool,
    },
    Settle {
        task: String,
        simulated: bool,
        outcome: String,
        text: Option<String>,
        input: Option<i64>,
        output: Option<i64>,
    },
}

pub(super) fn status(db: &Connection, id: &str, key: &str) -> Result<Option<String>> {
    if !workspace::exists(db, "planner_claim")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT state FROM planner_claim WHERE project=? AND task=?",
            params![id, key],
            |r| r.get(0),
        )
        .optional()?)
}

pub(in crate::work) fn record(
    db: &Connection,
    id: &str,
    pos: i64,
) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "planner_claim")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT task,state FROM planner_claim WHERE project=? AND position=?",
            params![id, pos],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn idle(action: &Action) -> Result<Value> {
    check(matches!(action, Action::Next))?;
    Ok(Value::Null)
}

pub(crate) fn run(anchor: &str) -> Result<Value> {
    process(anchor, false)
}
pub(crate) fn process(anchor: &str, application: bool) -> Result<Value> {
    handle(anchor, application, false)
}
#[cfg(feature = "conversation-build")]
pub(crate) fn browser_utility(anchor: &str) -> Result<Value> {
    handle(anchor, true, true)
}
fn handle(anchor: &str, application: bool, browser: bool) -> Result<Value> {
    #[cfg(not(feature = "conversation-build"))]
    check(!application)?;
    let mut frame: Value = serde_json::from_slice(&input::read_frame(16384)?)?;
    let project = frame
        .as_object_mut()
        .and_then(|x| x.remove("project"))
        .ok_or("project")?;
    let id = project.as_str().ok_or("project")?;
    let (_lock, root, mut db, ready) = acquire(false, false, true)?;
    check(ready && super::super::enabled(&db, anchor)?)?;
    open(&db, anchor)?;
    workspace::member(&db, anchor, id)?;
    open(&db, id)?;
    #[cfg(all(feature = "conversation-build", feature = "private-discovery"))]
    if browser && frame["kind"] == "take_delegation" {
        check(frame.as_object().ok_or("frame")?.len() == 3)?;
        return crate::intake::delegation::take(
            &mut db,
            &root,
            anchor,
            id,
            frame["task"].as_str().ok_or("task")?,
            frame["policy"].as_str().ok_or("policy")?,
        );
    }
    let action: Action = serde_json::from_value(frame)?;
    if !workspace::exists(&db, "planning_turn")? {
        return idle(&action);
    }
    #[cfg(feature = "conversation-build")]
    if browser && application {
        use crate::work::implementation::commit::program::conversation::{repair, update};
        if update::pending(&db, id)? {
            return update::control(&mut db, &root, anchor, id, action);
        }
        let reserved=match &action {
            Action::Next=>false,
            Action::Disclosure{task}|Action::Authorize{task,..}|Action::Recheck{task,..}|Action::Settle{task,..}=>
                workspace::exists(&db,"mcp_delegation")? && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM mcp_delegation WHERE project=? AND task=? AND taken IS NOT NULL)",
                params![id,task],|r|r.get::<_,bool>(0))?
        };
        if !reserved && repair::exists(&db, id)? {
            return repair::control(&mut db, &root, anchor, id, action);
        }
    }
    let (_, selected) = super::super::planning_page(
        &db,
        id,
        history::Action::Page {
            before: None,
            after: None,
            query: None,
        },
    )?;
    // Only internal constants select the claim table. The original plan
    // and its usage receipt remain unchanged throughout implementation.
    #[cfg(feature = "conversation-build")]
    let plan = if application {
        crate::work::implementation::commit::program::conversation::saved(&db, id, 0)?
    } else {
        None
    };
    #[cfg(not(feature = "conversation-build"))]
    let plan: Option<(i64, String, String)> = None;
    if browser {
        check(!matches!(action, Action::Next))?;
    }
    let table = if plan.is_some() {
        "utility_claim"
    } else {
        "planner_claim"
    };
    let selected = if let Some((pos, text, _)) = &plan {
        Some(resume::Selection {
            pos: *pos,
            text: text.clone(),
            earlier: None,
            prompt: String::new(),
            key: String::new(),
        })
    } else {
        selected
    };
    let Some(resume::Selection {
        pos,
        earlier,
        prompt,
        key,
        text,
    }) = selected
    else {
        return idle(&action);
    };
    #[cfg(feature = "conversation-build")]
    let (key, prompt) = if application {
        use crate::work::implementation::commit::program::conversation;
        let head: i64 = db.query_row(
            "SELECT max(position) FROM history WHERE project=?",
            [id],
            |r| r.get(0),
        )?;
        if earlier.is_some() || (plan.is_none() && pos != head) {
            return idle(&action);
        }
        let prompt = if browser {
            conversation::utility::request(&db, id, pos, &text, plan.is_some())?
        } else {
            conversation::prompt(&text)
        };
        if prompt.len() > 2048 {
            return idle(&action);
        }
        let (_, _, key) = conversation::binding(
            &db,
            &root,
            anchor,
            id,
            pos,
            &prompt,
            plan.as_ref().map(|p| p.2.as_str()),
            browser,
        )?;
        (key, prompt)
    } else {
        (key, prompt)
    };
    let claimed = if workspace::exists(&db, table)? {
        db.query_row(
            &format!("SELECT state FROM {table} WHERE project=? AND position=?"),
            params![id, pos],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    } else {
        None
    };
    if matches!(
        action,
        Action::Next | Action::Disclosure { .. } | Action::Authorize { .. }
    ) && claimed.is_some()
    {
        return idle(&action);
    }
    let Some(serial) = serial(&db)? else {
        return idle(&action);
    };
    let scope = json!({"project":id,"task":key,"prompt":prompt,"serial":serial});
    match action {
        Action::Next => (),
        Action::Disclosure { task } => check(task == key && claimed.is_none())?,
        Action::Authorize {
            task,
            serial: expected,
            simulated,
        } => {
            check(task == key && serial == expected && claimed.is_none())?;
            space(&root)?;
            let tx = db.transaction()?;
            tx.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {table}(
         project TEXT NOT NULL, position INTEGER NOT NULL, task TEXT PRIMARY KEY,
         serial INTEGER NOT NULL, simulated INTEGER NOT NULL, state TEXT NOT NULL,
         UNIQUE(project,position), FOREIGN KEY(project,position) REFERENCES planning_turn(project,position)) STRICT;"))?;
            check(
                tx.execute(
                    &format!(
                        "INSERT INTO {table} SELECT ?1,?2,?3,?4,?5,'sending'
         WHERE (SELECT count(*) FROM {table} WHERE project=?1)<128"
                    ),
                    params![id, pos, key, serial, simulated],
                )? == 1,
            )?;
            crate::work::queue::stamp(&tx, id, "planning", &key)?;
            if let Some(first) = earlier {
                resume::link(&tx, id, pos, first)?;
            }
            history::commit(tx)?;
        }
        Action::Recheck {
            task,
            serial: expected,
            simulated,
        } => {
            check(task == key && serial == expected)?;
            active(&db, id, &key, serial, simulated, table)?;
        }
        Action::Settle {
            task,
            simulated,
            outcome,
            text: answer,
            input,
            output,
        } => {
            check(task == key)?;
            active(&db, id, &key, serial, simulated, table)?;
            if outcome == "answered" {
                let raw = answer.ok_or("response")?;
                let (i, o) = (input.ok_or("input")?, output.ok_or("output")?);
                check((1..=922000).contains(&i) && (1..=128000).contains(&o))?;
                #[cfg(feature = "conversation-build")]
                if application {
                    return crate::work::implementation::commit::program::conversation::save(
                        &mut db, id, pos, &key, &raw, simulated, i, o, browser,
                    );
                }
                if let Ok(plan) = validate(&text, &raw) {
                    space(&root)?;
                    if simulated {
                        return save_simulation(&mut db, id, pos, &key, &raw, plan);
                    }
                    let import = serde_json::from_value(json!({"binding":key,"expected_task":key,
                  "receipt":{"source":key,"simulated":false,"verified":false,"outcome":"answered",
                  "input":i,"output":o,"plan":plan}}))?;
                    return clarification::install(&mut db, id, pos, &key, &text, import);
                }
            } else {
                check(
                    matches!(outcome.as_str(), "paused" | "unknown")
                        && answer.is_none()
                        && input.is_none()
                        && output.is_none(),
                )?;
            }
            let state = if outcome == "answered" {
                "invalid"
            } else {
                &outcome
            };
            let tx = db.transaction()?;
            check(
                tx.execute(
                    &format!("UPDATE {table} SET state=? WHERE task=? AND state='sending'"),
                    params![state, key],
                )? == 1,
            )?;
            history::commit(tx)?;
            return Ok(json!({"state":state}));
        }
    }
    Ok(scope)
}

fn active(
    db: &Connection,
    id: &str,
    key: &str,
    serial: i64,
    simulated: bool,
    table: &str,
) -> Result<()> {
    check(db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project=? AND task=? AND serial=? AND simulated=? AND state='sending')"),params![id,key,serial,simulated],|r|r.get(0))?)
}

pub(super) fn finish(db: &Connection, id: &str, key: &str, state: &str) -> Result<()> {
    if workspace::exists(db, "planner_claim")? {
        db.execute(
            "UPDATE planner_claim SET state=? WHERE project=? AND task=? AND state='sending'",
            params![state, id, key],
        )?;
    }
    Ok(())
}

pub(crate) fn serial(db: &Connection) -> Result<Option<i64>> {
    let serial: i64 = if workspace::exists(db, "chat_grant")? {
        if db.query_row("SELECT EXISTS(SELECT 1 FROM chat_grant WHERE phase NOT IN ('closed','expired','paused'))",[],|r|r.get::<_,bool>(0))? {return Ok(None);}
        db.query_row("SELECT coalesce(sum(serial),0) FROM chat_grant", [], |r| {
            r.get(0)
        })?
    } else {
        0
    };
    Ok(Some(serial))
}
