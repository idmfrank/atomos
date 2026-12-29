//! One operation on a dedicated authenticated Unix connection. No worker or model calls.
use super::*;
#[cfg(feature = "conversation-build")]
#[path = "delegation.rs"]
pub(crate) mod delegation;
#[path = "task_control.rs"]
mod task_control;
use rustix::net::sockopt::{set_socket_timeout, socket_peercred, Timeout};
use std::io::Read;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    policy_sha256: String,
    expires: i64,
    request_id: String,
    operation: Operation,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "name", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    #[cfg(feature = "conversation-build")]
    ReviewDelegation {
        project_id: String,
        project_name: String,
        plan: i64,
        number: u32,
    },
    #[cfg(feature = "conversation-build")]
    GetInferenceBudget {
        project_id: String,
        project_name: String,
    },
    #[cfg(feature = "conversation-build")]
    AuthorizeInference {
        project_id: String,
        project_name: String,
        plan: i64,
        number: u32,
        review: String,
        expires_at: i64,
        max_calls: u32,
        max_units: u32,
        owner_confirmed: bool,
        included_only: bool,
    },
    #[cfg(feature = "conversation-build")]
    DelegateTask {
        project_id: String,
        project_name: String,
        plan: i64,
        number: u32,
        review: String,
        expires_at: i64,
        max_calls: u32,
        max_units: u32,
        confirmation: String,
    },
    GetTaskStatus {
        project_id: String,
        plan: i64,
        number: u32,
    },
    GetTaskResult {
        project_id: String,
        plan: i64,
        number: u32,
    },
    CancelTask {
        project_id: String,
        project_name: String,
        plan: i64,
        number: u32,
        review: String,
    },
    StartPlanning {
        project_id: String,
        project_name: String,
        position: i64,
    },
    AnswerClarification {
        project_id: String,
        project_name: String,
        position: i64,
        review: String,
        answer: String,
    },
    ApproveWork {
        project_id: String,
        project_name: String,
        position: i64,
        review: String,
    },
    CreateGithubProject {
        project_name: String,
        repository_slug: String,
        owner_login: String,
        confirmed: bool,
    },
    GetRepositoryStatus {
        project_id: Option<String>,
    },
    CreateProject {
        project_name: String,
    },
    SubmitTask {
        project_id: String,
        project_name: String,
        title: String,
        #[serde(default)]
        details: String,
    },
}

fn current(path: &Path, env: &Envelope, selection: &str) -> Result<(String, String, Value)> {
    let file = File::options()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let meta = file.metadata()?;
    check(
        path.is_absolute()
            && meta.is_file()
            && meta.nlink() == 1
            && meta.len() <= 16384
            && (meta.uid() == 0 || meta.uid() == rustix::process::geteuid().as_raw())
            && matches!(meta.mode() & 0o7777, 0o400 | 0o440 | 0o600 | 0o640),
    )?;
    let mut raw = Vec::new();
    file.take(16385).read_to_end(&mut raw)?;
    check(raw.len() as u64 == meta.len() && digest(&raw) == env.policy_sha256)?;
    let p: Value = serde_json::from_slice(&raw)?;
    if matches!(
        env.operation,
        Operation::CreateGithubProject { .. } | Operation::GetRepositoryStatus { .. }
    ) {
        check(p["provision"].as_str().is_some())?;
    } else if !matches!(
        env.operation,
        Operation::CreateProject { .. } | Operation::SubmitTask { .. }
    ) {
        check(p["planning"] == true)?;
    }
    if matches!(
        env.operation,
        Operation::GetTaskStatus { .. }
            | Operation::GetTaskResult { .. }
            | Operation::CancelTask { .. }
    ) {
        check(p["task_controls"] == true)?;
    }
    #[cfg(feature = "conversation-build")]
    if let Operation::ReviewDelegation { project_id, .. }
    | Operation::GetInferenceBudget { project_id, .. }
    | Operation::AuthorizeInference { project_id, .. }
    | Operation::DelegateTask { project_id, .. } = &env.operation
    {
        check(
            p["task_controls"] == true
                && p["delegation"]["project"] == *project_id
                && p["delegation"]["max_calls"] == 1
                && p["delegation"]["max_units"] == 1050000
                && delegation::allowed(&p["delegation"], &env.operation)
                && env.expires <= p["grant"]["expires_at"].as_i64().ok_or("deadline")?,
        )?;
    }
    let g = &p["grant"];
    let anchor = g["anchor"].as_str().ok_or("anchor")?;
    let sender = p["intake"].as_str().ok_or("sender")?;
    key(anchor)?;
    label(sender)?;
    let selected = DiscoverySelection::load(selection)?;
    check(
        matches!(selected.selection,ProjectAccess::Workspace(mode) if mode=="active_with_progress")
            && selected.anchor == anchor
            && selected.expires_at == g["expires_at"].as_i64().ok_or("deadline")?,
    )?;
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    )?;
    check(
        g["selection"] == "active_with_progress"
            && g["renewable"] == true
            && p["valid_from"].as_i64().ok_or("grant")? <= now
            && now < g["expires_at"].as_i64().ok_or("deadline")?
            && now < env.expires
            && env.expires <= now + 900,
    )?;
    Ok((anchor.into(), sender.into(), p["delegation"].clone()))
}

pub(super) fn serve() -> Result<Value> {
    let args = env::args().skip(2).collect::<Vec<_>>();
    let [policy, selection, peer] = args.as_slice() else {
        return Err("usage".into());
    };
    let uid = peer.parse::<u32>()?;
    let cred = socket_peercred(io::stdin())?;
    check(uid != 0 && cred.uid.as_raw() == uid && cred.pid.as_raw_nonzero().get() > 0)?;
    set_socket_timeout(
        io::stdin(),
        Timeout::Recv,
        Some(std::time::Duration::from_secs(2)),
    )?;
    let mut raw = Vec::new();
    io::stdin().take(16385).read_to_end(&mut raw)?;
    check(raw.len() <= 16384)?;
    let env: Envelope = serde_json::from_slice(&raw)?;
    key(&env.request_id)?;
    let permit = || current(Path::new(policy), &env, selection);
    permit()?;
    let read_review = false;
    #[cfg(feature = "conversation-build")]
    let read_review = read_review
        || matches!(
            env.operation,
            Operation::ReviewDelegation { .. } | Operation::GetInferenceBudget { .. }
        );
    let (_lock, root, mut db, ready) = acquire_catalog(
        false,
        false,
        true,
        read_review
            || matches!(
                env.operation,
                Operation::GetTaskStatus { .. } | Operation::GetTaskResult { .. }
            ),
    )?;
    let (anchor, sender, _budget) = permit()?;
    check(ready && work::enabled(&db, &anchor)?)?;
    open(&db, &anchor)?;
    if let Operation::GetTaskStatus {
        project_id,
        plan,
        number,
    }
    | Operation::GetTaskResult {
        project_id,
        plan,
        number,
    } = &env.operation
    {
        let response =
            task_control::inspect(&db, &env, &anchor, &sender, project_id, *plan, *number)?;
        permit()?;
        return Ok(response);
    }
    #[cfg(feature = "conversation-build")]
    if let Operation::GetInferenceBudget {
        project_id,
        project_name,
    } = &env.operation
    {
        let result = delegation::status(&db, &_budget, &anchor, project_id, project_name)?;
        permit()?;
        return Ok(result);
    }
    if let Operation::GetRepositoryStatus {
        project_id: Some(id),
    } = &env.operation
    {
        let receipt = association::status(&db, &anchor, id)?;
        permit()?;
        return Ok(receipt);
    }
    // Stable across access-token rotation. Bind a retry to its original
    // operation, destination and exact content, including after a lost reply.
    let token =
        digest(format!("mcp-intake-v1\n{anchor}\n{}", env.request_id).as_bytes())[..32].to_owned();
    let created: Option<String> = db
        .query_row(
            "SELECT id FROM project WHERE request_key=?",
            [&token],
            |r| r.get(0),
        )
        .optional()?;
    let hosted = hosted::receipt(&db, &token)?;
    if matches!(env.operation, Operation::GetRepositoryStatus { .. }) {
        let saved = hosted.ok_or("no receipt")?;
        check(db.query_row(
            "SELECT channel='mcp' FROM hosted_request WHERE token=?",
            [&token],
            |r| r.get(0),
        )?)?;
        if saved["state"] == "verified" {
            check(workspace::trash_revision(&db, saved["id"].as_str().ok_or("id")?)? == 0)?;
        }
        permit()?;
        return Ok(remote_response(&saved, &env.request_id));
    }
    check(hosted.is_none() || matches!(env.operation, Operation::CreateGithubProject { .. }))?;
    let submitted: Option<(String, i64)> = db
        .query_row(
            "SELECT project,position FROM message_event WHERE token=?",
            [&token],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    use work::assisted::clarification::delegated::{self, Action};
    let prior = workspace::exists(&db, "mcp_decision")?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_decision WHERE token=?)",
            [&token],
            |r| r.get::<_, bool>(0),
        )?;
    let cancelled = task_control::previous(&db, &token)?;
    check(cancelled.is_none() || matches!(env.operation, Operation::CancelTask { .. }))?;
    let reserved = workspace::exists(&db, "mcp_delegation")?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_delegation WHERE token=?)",
            [&token],
            |r| r.get::<_, bool>(0),
        )?;
    let recovered = workspace::exists(&db, "mcp_dispatch")?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_dispatch WHERE token=?)",
            [&token],
            |r| r.get::<_, bool>(0),
        )?;
    let reserved = reserved || recovered;
    #[cfg(feature = "conversation-build")]
    let reserved = reserved
        && !matches!(
            env.operation,
            Operation::DelegateTask { .. } | Operation::AuthorizeInference { .. }
        );
    check(!reserved)?;
    let receipt = match &env.operation {
        #[cfg(feature = "conversation-build")]
        Operation::GetInferenceBudget { .. } => unreachable!(),
        #[cfg(feature = "conversation-build")]
        Operation::ReviewDelegation { .. }
        | Operation::DelegateTask { .. }
        | Operation::AuthorizeInference { .. } => {
            check(!prior && created.is_none() && submitted.is_none())?;
            delegation::apply(
                &_budget,
                &mut db,
                &root,
                &anchor,
                &sender,
                &env,
                &token,
                || permit().map(|_| ()),
            )?
        }
        Operation::GetTaskStatus { .. } | Operation::GetTaskResult { .. } => unreachable!(),
        Operation::CancelTask { .. } => {
            check(!prior && created.is_none() && submitted.is_none())?;
            task_control::cancel(&mut db, &env, &anchor, &sender, &token, cancelled, || {
                permit().map(|_| ())
            })?
        }
        Operation::StartPlanning {
            project_id: id,
            project_name,
            position,
        }
        | Operation::AnswerClarification {
            project_id: id,
            project_name,
            position,
            ..
        }
        | Operation::ApproveWork {
            project_id: id,
            project_name,
            position,
            ..
        } => {
            check(created.is_none() && (submitted.is_none() || prior) && *position > 1)?;
            key(id)?;
            label(project_name)?;
            check(
                active_projects(&db, &anchor)?
                    .iter()
                    .any(|item| item["id"] == *id && item["name"] == *project_name),
            )?;
            check(dialog::describe(&db, id)?["phase"] == "closed")?;
            let action = match &env.operation {
                Operation::StartPlanning { .. } => Action::Start,
                Operation::AnswerClarification { review, answer, .. } => {
                    Action::Answer(review, answer)
                }
                Operation::ApproveWork { review, .. } => Action::Approve(review),
                _ => unreachable!(),
            };
            let request = delegated::Request {
                id,
                source: *position,
                action,
                token: &token,
                sender: &sender,
                policy: &env.policy_sha256,
                expires: env.expires,
                intent: digest(&serde_json::to_vec(&env.operation)?),
            };
            let mut out = request.apply(&mut db, &root, || permit().map(|_| ()))?;
            out["request_id"] = json!(env.request_id);
            out["project_id"] = json!(id);
            out["position"] = json!(position);
            out
        }
        Operation::GetRepositoryStatus { .. } => unreachable!(),
        Operation::CreateGithubProject {
            project_name,
            repository_slug,
            owner_login,
            confirmed,
        } => {
            check(*confirmed && !prior && submitted.is_none() && hosted::enabled(&db)?)?;
            let current: Value = serde_json::from_slice(&fs::read(policy)?)?;
            check(
                current["provision"] == *owner_login
                    && db.query_row(
                        "SELECT owner=? FROM hosted_policy WHERE anchor=?",
                        params![owner_login, anchor],
                        |r| r.get(0),
                    )?,
            )?;
            permit()?;
            let saved = hosted::request(
                &mut db,
                &anchor,
                &token,
                project_name,
                repository_slug,
                "mcp",
                Some((&env.policy_sha256, env.expires)),
            )?;
            remote_response(&saved, &env.request_id)
        }
        Operation::CreateProject { project_name } => {
            check(!hosted::enabled(&db)?)?;
            check(!prior && submitted.is_none())?;
            if let Some(id) = created {
                check(workspace::trash_revision(&db, &id)? == 0)?;
            } else {
                check(active_projects(&db, &anchor)?.len() < 33)?;
            }
            let value = create_checked(
                &mut db,
                &root,
                &Request::Create {
                    key: token,
                    name: project_name.clone(),
                },
                Some(&anchor),
                |_, _| permit().map(|_| ()),
            )?;
            json!({"state":"created","project_id":value["id"],"request_id":env.request_id})
        }
        Operation::SubmitTask {
            project_id: id,
            project_name,
            title,
            details,
        } => {
            check(
                !prior
                    && created.is_none()
                    && (1..=240).contains(&title.len())
                    && title.trim() == title
                    && !title.chars().any(char::is_control)
                    && details.len() <= 3000
                    && details.trim() == details,
            )?;
            label(project_name)?;
            key(id)?;
            check(
                active_projects(&db, &anchor)?
                    .iter()
                    .any(|item| item["id"] == *id && item["name"] == *project_name),
            )?;
            let body = if details.is_empty() {
                title.clone()
            } else {
                format!("{title}\n{details}")
            };
            if let Some((other, pos)) = submitted {
                check(other==*id && db.query_row("SELECT EXISTS(SELECT 1 FROM mcp_submission WHERE project=? AND position=? AND token=?)",
                    params![id,pos,token],|r|r.get::<_,bool>(0))?)?;
            } else {
                check(dialog::describe(&db, id)?["phase"] == "closed")?;
                let view = work::project_progress(&db, id)?;
                check(
                    view.tasks.len() + view.activity.len() + view.requests.len()
                        < progress::MAX_ROWS,
                )?;
                check(!db.query_row("SELECT EXISTS(SELECT 1 FROM message_event WHERE project=? AND body=? AND revision=1)",
                    params![id,body],|r|r.get::<_,bool>(0))?)?;
            }
            let result = work::post_checked(&mut db, &root, id, token.clone(), body, |tx, pos| {
                tx.execute_batch("CREATE TABLE IF NOT EXISTS mcp_submission(
                   project TEXT NOT NULL, position INTEGER NOT NULL, token TEXT NOT NULL UNIQUE,
                   sender TEXT NOT NULL, PRIMARY KEY(project,position),
                   FOREIGN KEY(project,position) REFERENCES message_event(project,position)) STRICT;")?;
                tx.execute(
                    "INSERT INTO mcp_submission VALUES(?,?,?,?)",
                    params![id, pos, token, sender],
                )?;
                let view = work::project_progress(tx, id)?;
                check(
                    view.requests
                        .iter()
                        .any(|t| t.position == pos as u64 && t.title == *title),
                )?;
                check(serde_json::to_vec(&view)?.len() + 512 < progress::READ_LIMIT)?;
                permit().map(|_| ())
            })?;
            check(result["state"] == "committed")?;
            let pos: i64 = db.query_row(
                "SELECT position FROM mcp_submission WHERE token=?",
                [&token],
                |r| r.get(0),
            )?;
            json!({"state":"received","request_id":env.request_id,"project_id":id,"position":pos})
        }
    };
    permit()?;
    Ok(receipt)
}

fn remote_response(saved: &Value, key: &str) -> Value {
    let mut result = json!({"request_id":key,"state":saved["state"],"owner_login":saved["owner"],"repository_slug":saved["slug"]});
    if saved["state"] == "verified" {
        result["project_id"] = saved["id"].clone();
        result["repository_id"] = saved["repository_id"].clone();
        result["main"] = saved["tip"].clone();
    }
    result
}
