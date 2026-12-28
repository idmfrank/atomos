//! A nonrenewable reservation per approved plan within a project ceiling. The OAuth receiver
//! can reserve work but cannot read a credential or supply a provider prompt.
use super::*;
use work::assisted::{clarification::delegated, worker};
use work::implementation::commit::program::conversation;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS mcp_delegation(
 project TEXT NOT NULL,source INTEGER NOT NULL,token TEXT NOT NULL UNIQUE,
 intent TEXT NOT NULL,task TEXT NOT NULL UNIQUE,policy TEXT NOT NULL,sender TEXT NOT NULL,
 serial INTEGER NOT NULL, deadline INTEGER NOT NULL, taken INTEGER,
 units INTEGER, passed INTEGER,total INTEGER,pinned INTEGER,
 PRIMARY KEY(project,source), FOREIGN KEY(project,source) REFERENCES mcp_approval(project,source)
) STRICT;";

// Explicit policy modes. A legacy one-shot grant never unlocks mobile budgets.
pub(super) fn allowed(rule: &Value, op: &Operation) -> bool {
    let fixed = rule["approval_sha256"]
        .as_str()
        .is_some_and(|s| s.len() == 64);
    let mobile = rule["lifetime_calls"]
        .as_u64()
        .is_some_and(|n| (1..=128).contains(&n));
    rule.as_object().is_some_and(|r| r.len() == 4)
        && match op {
            Operation::DelegateTask { .. } => fixed,
            Operation::ReviewDelegation { .. } => fixed || mobile,
            _ => mobile,
        }
}

fn count(db: &Connection, id: &str) -> Result<i64> {
    if !workspace::exists(db, "mcp_delegation")? {
        return Ok(0);
    }
    Ok(db.query_row(
        "SELECT count(*) FROM mcp_delegation WHERE project=?",
        [id],
        |r| r.get(0),
    )?)
}

pub(super) fn status(
    db: &Connection,
    budget: &Value,
    anchor: &str,
    id: &str,
    name: &str,
) -> Result<Value> {
    check(
        active_projects(db, anchor)?
            .iter()
            .any(|p| p["id"] == id && p["name"] == name),
    )?;
    let ceiling = budget["lifetime_calls"].as_i64().ok_or("policy")?;
    let used = count(db, id)?;
    Ok(
        json!({"project_id":id,"lifetime_calls":ceiling,"reserved_calls":used,
        "remaining_calls":(ceiling-used).max(0),"units_per_call":1050000}),
    )
}

// Preserve every old receipt including expired, interrupted and unknown sends.
// The catalog lock and transaction also cover the first mobile reservation.
fn prepare(tx: &Connection) -> Result<()> {
    if workspace::exists(tx, "mcp_delegation")?
        && tx.query_row(
            "SELECT pk=0 FROM pragma_table_info('mcp_delegation') WHERE name='source'",
            [],
            |r| r.get::<_, bool>(0),
        )?
    {
        tx.execute_batch("ALTER TABLE mcp_delegation RENAME TO previous_delegations;")?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(
            "INSERT INTO mcp_delegation SELECT * FROM previous_delegations;
            DROP TABLE previous_delegations;",
        )?;
    } else {
        tx.execute_batch(SCHEMA)?;
    }
    Ok(())
}

fn clock(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT unixepoch()", [], |r| r.get(0))?)
}

fn selection(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    pos: i64,
    sender: &str,
) -> Result<Value> {
    let (body, examples): (String, String) = db.query_row(
        "SELECT e.body,t.acceptance FROM mcp_approval a JOIN mcp_submission m
         ON m.project=a.project AND m.position=a.source AND m.sender=a.sender
         JOIN message_event e ON e.project=m.project AND e.position=m.position AND e.token=m.token
         JOIN planned_task t ON t.project=a.project AND t.source=a.source
         JOIN project_plan p ON p.project=a.project AND p.source=a.source AND p.saved=a.saved
         WHERE a.project=? AND a.source=? AND a.sender=? AND a.effect='plan_only'
         AND a.state='planned' AND t.ordinal=1 AND t.state='planned' AND t.action=e.body
         AND p.input=0 AND p.output=0 AND json_array_length(p.response,'$.tasks')=1",
        params![id, pos, sender],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(
        !body.contains('\n')
            && delegated::choice(&body).is_none()
            && dialog::describe(db, id)?["phase"] == "closed",
    )?;
    let cases: Vec<(Value, Value)> =
        serde_json::from_str(examples.strip_prefix("Examples ").ok_or("examples")?)?;
    check((3..=8).contains(&cases.len()))?;
    let (source, text, fingerprint) = conversation::saved(db, id, 0)?.ok_or("changed")?;
    check(source == pos && text == body)?;
    // Require the single-turn JSON contract as well as the saved-plan checks.
    let prompt = conversation::utility::independent(db, id, pos, &body)?;
    let (_, _, task) =
        conversation::binding(db, root, anchor, id, pos, &prompt, Some(&fingerprint), true)?;
    Ok(json!({"task":task,"prompt":prompt}))
}

// Additional receipt for a single owner-confirmed handoff of an expired,
// never claimed mobile reservation. No release, replacement or extra slot.
const DISPATCH: &str = "CREATE TABLE IF NOT EXISTS mcp_dispatch(
 project TEXT NOT NULL,source INTEGER NOT NULL,token TEXT NOT NULL UNIQUE,
 intent TEXT NOT NULL,policy TEXT NOT NULL,previous_deadline INTEGER NOT NULL,
 confirmed INTEGER NOT NULL, PRIMARY KEY(project,source),
 FOREIGN KEY(project,source) REFERENCES mcp_delegation(project,source)
) STRICT;";

#[derive(PartialEq)]
struct Held {
    task: String,
    policy: String,
    sender: String,
    serial: i64,
    deadline: i64,
}

fn held(db: &Connection, id: &str, pos: i64) -> Result<Option<Held>> {
    if !workspace::exists(db, "mcp_delegation")? {
        return Ok(None);
    }
    let row = db
        .query_row(
            "SELECT task,policy,sender,serial,deadline,
    taken IS NULL AND units IS NULL AND passed IS NULL AND total IS NULL AND pinned IS NULL
    FROM mcp_delegation WHERE project=? AND source=?",
            params![id, pos],
            |r| {
                Ok((
                    Held {
                        task: r.get(0)?,
                        policy: r.get(1)?,
                        sender: r.get(2)?,
                        serial: r.get(3)?,
                        deadline: r.get(4)?,
                    },
                    r.get::<_, bool>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((slot, empty)) = row else {
        return Ok(None);
    };
    check(empty)?;
    if workspace::exists(db, "mcp_dispatch")? {
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_dispatch WHERE project=? AND source=?)",
            params![id, pos],
            |r| r.get::<_, bool>(0),
        )?)?;
    }
    for table in ["utility_claim", "commit_job"] {
        if workspace::exists(db, table)? {
            let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE task=?)");
            check(!db.query_row(&sql, [&slot.task], |r| r.get::<_, bool>(0))?)?;
        }
    }
    Ok(Some(slot))
}

pub(super) fn apply(
    budget: &Value,
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    sender: &str,
    env: &Envelope,
    token: &str,
    permit: impl Fn() -> Result<()>,
) -> Result<Value> {
    let (id, name, pos, number) = match &env.operation {
        Operation::ReviewDelegation {
            project_id,
            project_name,
            plan,
            number,
        }
        | Operation::AuthorizeInference {
            project_id,
            project_name,
            plan,
            number,
            ..
        }
        | Operation::DelegateTask {
            project_id,
            project_name,
            plan,
            number,
            ..
        } => (project_id, project_name, *plan, *number),
        _ => return Err("operation".into()),
    };
    key(id)?;
    check(
        pos > 1
            && number == 1
            && active_projects(db, anchor)?
                .iter()
                .any(|p| p["id"] == *id && p["name"] == *name),
    )?;
    let intent = digest(&serde_json::to_vec(&env.operation)?);
    let receipt = || json!({"state":"reserved","request_id":env.request_id,"project_id":id,"plan":pos,"number":number});
    let (owner, state) = delegated::approval(db, id, pos)?.ok_or("approval")?;
    check(owner == sender)?;
    if state != "planned" {
        check(matches!(env.operation, Operation::ReviewDelegation { .. }))?;
        return Ok(
            json!({"state":"local","project_id":id,"plan":pos,"number":number,"max_calls":0,"max_units":0}),
        );
    }
    // The original and recovery receipt each replay without a wake. Reject a
    // token from any other plan before considering a new authorization.
    for table in ["mcp_delegation", "mcp_dispatch"] {
        if workspace::exists(db, table)? {
            let sql = format!("SELECT project,source,intent,policy FROM {table} WHERE token=?");
            if let Some((p, n, i, h)) = db
                .query_row(&sql, [token], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })
                .optional()?
            {
                check(p == *id && n == pos && intent == i && h == env.policy_sha256)?;
                return Ok(receipt());
            }
        }
    }
    let limit = budget["lifetime_calls"].as_i64().unwrap_or(1);
    let spent = count(db, id)?;
    let now = clock(db)?;
    let old = held(db, id, pos)?;
    let offer = selection(db, root, anchor, id, pos, sender)?;
    let task = offer["task"].as_str().ok_or("task")?;
    let serial = worker::serial(db)?.ok_or("busy")?;
    if let Some(ref slot) = old {
        check(
            budget.get("lifetime_calls").is_some()
                && spent <= limit
                && slot.task == task
                && slot.policy == env.policy_sha256
                && slot.sender == sender
                && slot.serial == serial
                && slot.deadline <= now,
        )?;
    } else {
        check(spent < limit)?;
    }
    let deadline = match &env.operation {
        Operation::ReviewDelegation { .. } => now + 600,
        Operation::AuthorizeInference {
            expires_at,
            max_calls: 1,
            max_units: 1050000,
            owner_confirmed: true,
            included_only: true,
            ..
        } => *expires_at,
        Operation::DelegateTask {
            expires_at,
            max_calls: 1,
            max_units: 1050000,
            confirmation,
            ..
        } => {
            // The connected client never receives the owner's one-use phrase
            // from discovery. Bind it to the exact request and private checks.
            let (title,checks):(String,String)=db.query_row("SELECT action,acceptance FROM planned_task WHERE project=? AND source=? AND ordinal=1",
                params![id,pos],|r|Ok((r.get(0)?,r.get(1)?)))?;
            let code = confirmation
                .strip_prefix("APPROVE INCLUDED ONLY ")
                .ok_or("approval")?;
            check(
                code.len() == 32
                    && code.bytes().all(|b| b.is_ascii_hexdigit())
                    && budget["approval_sha256"]
                        == digest(format!("{confirmation}\n{title}\n{checks}").as_bytes()),
            )?;
            *expires_at
        }
        _ => return Err("budget".into()),
    };
    check(deadline > now && deadline <= now + 600)?;
    let mut view = json!({"state":"review","project_id":id,"plan":pos,"number":number,"expires_at":deadline,
        "method":"POST","destination":"https://api.openai.com/v1/responses",
        "body":{"model":"gpt-6.3-astra","input":[{"role":"user","content":offer["prompt"]}],
         "reasoning":{"effort":"low"},"stream":true,"store":false},
        "route":"chatgpt_plan","max_calls":1,"max_units":1050000,"provider_output_token_cap":null,
        "tools":0,"retries":0,"redirects":0,"incremental_spend":0,"publish":false});
    if budget.get("lifetime_calls").is_some() {
        view["budget"] = status(db, budget, anchor, id, name)?;
    }
    if old.is_some() {
        view["recovery"] = json!("unclaimed");
    }
    let expected = digest(&serde_json::to_vec(&(
        "delegation-v1",
        anchor,
        sender,
        name,
        &env.policy_sha256,
        task,
        serial,
        &view,
    ))?);
    if let Operation::DelegateTask { review, .. } | Operation::AuthorizeInference { review, .. } =
        &env.operation
    {
        check(*review == expected)?;
        let tx = db.transaction()?;
        prepare(&tx)?;
        check(count(&tx, id)? == spent && held(&tx, id, pos)? == old)?;
        let until = deadline.min(env.expires);
        check(until > clock(&tx)?)?;
        if let Some(slot) = old {
            tx.execute_batch(DISPATCH)?;
            tx.execute("INSERT INTO mcp_dispatch(project,source,token,intent,policy,previous_deadline,confirmed)
                VALUES(?,?,?,?,?,?,unixepoch())",params![id,pos,token,intent,env.policy_sha256,slot.deadline])?;
            check(
                tx.execute(
                    "UPDATE mcp_delegation SET deadline=? WHERE project=? AND source=?
                AND task=? AND deadline<=unixepoch() AND taken IS NULL AND units IS NULL",
                    params![until, id, pos, task],
                )? == 1,
            )?;
        } else {
            check(spent < limit)?;
            tx.execute("INSERT INTO mcp_delegation(project,source,token,intent,task,policy,sender,serial,deadline)
                VALUES(?,?,?,?,?,?,?,?,?)",params![id,pos,token,intent,task,env.policy_sha256,sender,serial,until])?;
        }
        permit()?;
        history::commit(tx)?;
        let mut out = receipt();
        out["wake"] = json!(task);
        return Ok(out);
    }
    view["review"] = json!(expected);
    Ok(view)
}

// Only the private account controller can consume a reservation. An interrupted
// handoff never returns it to the pool, even when provider usage is unknown.
pub(crate) fn take(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    policy: &str,
) -> Result<Value> {
    let tx = db.transaction()?;
    check(active_projects(&tx, anchor)?.iter().any(|p| p["id"] == id))?;
    let (pos,sender,deadline,serial):(i64,String,i64,i64)=tx.query_row(
        "SELECT source,sender,deadline,serial FROM mcp_delegation WHERE project=? AND task=? AND policy=? AND taken IS NULL",
        params![id,task,policy],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    check(worker::serial(&tx)? == Some(serial))?;
    let offer = selection(&tx, root, anchor, id, pos, &sender)?;
    check(offer["task"] == task)?;
    check(tx.execute("UPDATE mcp_delegation SET taken=unixepoch() WHERE project=? AND task=? AND taken IS NULL AND deadline>unixepoch()",params![id,task])?==1)?;
    history::commit(tx)?;
    Ok(
        json!({"project":id,"task":task,"serial":serial,"prompt":offer["prompt"],"deadline":deadline}),
    )
}
