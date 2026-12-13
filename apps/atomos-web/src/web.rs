use crate::{
    auth::{self, Login},
    config::Config,
};
use atomos_tasks::{
    worker::{Command, Handle, Response as WorkerResponse, ServiceError},
    Error, State,
};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    body::{Body, Bytes},
    header, Method, Request, Response, StatusCode,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

pub type Reply = Response<Full<Bytes>>;
struct Session {
    id: String,
    csrf: String,
    expires: Instant,
}
struct Security {
    sessions: VecDeque<Session>,
    attempts: VecDeque<Instant>,
}
pub struct App {
    pub config: Config,
    pub handle: Handle,
    scope: Option<String>,
    security: Mutex<Security>,
    login_slot: Semaphore,
    commands: Arc<Semaphore>,
    #[cfg(test)]
    pub login_override: Option<fn(&str, &str) -> bool>,
}
fn random() -> Result<String, ()> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .map_err(|_| ())?
        .read_exact(&mut bytes)
        .map_err(|_| ())?;
    Ok(bytes.iter().map(|v| format!("{v:02x}")).collect())
}
fn constant_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0, |n, (a, b)| n | (a ^ b)) == 0
}
pub fn state(s: State) -> &'static str {
    match s {
        State::Queued => "queued",
        State::Running => "running",
        State::WaitingApproval => "waiting_approval",
        State::Cancelling => "cancelling",
        State::Interrupted => "interrupted",
        State::Completed => "completed",
        State::Failed => "failed",
        State::Cancelled => "cancelled",
    }
}
fn reply(code: StatusCode, value: Value) -> Reply {
    let mut r = Response::new(Full::new(Bytes::from(value.to_string())));
    *r.status_mut() = code;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    r
}
fn error(code: StatusCode, label: &'static str) -> Reply {
    reply(code, json!({"error":label}))
}
fn one<'a>(h: &'a hyper::HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = h.get_all(name).iter();
    let v = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    Some(v)
}
fn cookie(h: &hyper::HeaderMap) -> Option<&str> {
    let mut found = None;
    for part in one(h, "cookie")?.split(';') {
        let (name, value) = part.trim().split_once('=')?;
        if name == "__Host-atomos" {
            if found.is_some() || value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            found = Some(value);
        }
    }
    found
}
impl App {
    pub fn new(config: Config, handle: Handle) -> Result<Self, ()> {
        random()?; // Refuse readiness without kernel randomness.
        // Use the actor's admitted binding, never a second filesystem snapshot.
        let scope = handle.local_scope().map(str::to_owned);
        if config.tools.is_some() != scope.is_some()
            || (scope.is_some() && !handle.matches_local_owner(&config.owner))
        {
            return Err(());
        }
        Ok(Self {
            config,
            handle,
            scope,
            security: Mutex::new(Security {
                sessions: VecDeque::new(),
                attempts: VecDeque::new(),
            }),
            login_slot: Semaphore::new(1),
            commands: Arc::new(Semaphore::new(4)),
            #[cfg(test)]
            login_override: None,
        })
    }
    fn session(&self, h: &hyper::HeaderMap) -> Option<String> {
        let token = cookie(h)?;
        let mut s = self.security.lock().ok()?;
        s.sessions.retain(|s| s.expires > Instant::now());
        Some(
            s.sessions
                .iter()
                .find(|s| constant_eq(&s.id, token))?
                .csrf
                .clone(),
        )
    }
    async fn command(&self, c: Command) -> Reply {
        let Ok(permit) = self.commands.clone().try_acquire_owned() else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "busy");
        };
        let handle = self.handle.clone();
        let result = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            handle.request(c)
        })
        .await;
        match result {
            Ok(Ok(WorkerResponse::Task(t))) => {
                let mut body = json!({
                    "id":t.id, "state":state(t.state), "dispatches":t.dispatches,
                    "failure":t.failure, "synthetic":self.config.tools.is_none()
                });
                if let Some(audit) = t.report {
                    if audit.decision == "allow" && t.dispatches == 0
                        && t.failure.as_deref() == Some("fixture_mismatch")
                    {
                        body["dispatch_denial"] = json!("binding_mismatch");
                    }
                    body["report_policy"] = json!(audit);
                }
                reply(StatusCode::OK, body)
            }
            Ok(Ok(WorkerResponse::Actions(actions))) => reply(
                StatusCode::OK,
                json!({"actions":actions.iter().map(|a|json!({"id":a.id,"state":a.state,"effect_present":a.effect_present,"passed":a.passed,"outcome_uncertain":a.outcome_uncertain})).collect::<Vec<_>>(),"synthetic":self.config.tools.is_none()}),
            ),
            Ok(Ok(WorkerResponse::Events(e))) => reply(
                StatusCode::OK,
                json!({"events":e.iter().map(|e|json!({"cursor":e.cursor,"id":e.task_id,"state":state(e.state)})).collect::<Vec<_>>(),"synthetic":self.config.tools.is_none()}),
            ),
            Ok(Ok(WorkerResponse::LocalResult(result))) => {
                let result = result.and_then(|s|serde_json::from_str::<Value>(&s).ok());
                let output = result.as_ref().and_then(|v|v.get("output")).cloned();
                let action = result.as_ref().and_then(|v|v.get("action")).cloned();
                reply(StatusCode::OK, json!({"output":output,"action":action,"synthetic":false}))
            },
            Ok(Err(ServiceError::Runtime(Error::Conflict))) => {
                error(StatusCode::CONFLICT, "key_conflict")
            }
            Ok(Err(ServiceError::Runtime(Error::Missing))) => {
                error(StatusCode::NOT_FOUND, "missing")
            }
            Ok(Err(ServiceError::Runtime(Error::Capacity))) | Ok(Err(ServiceError::Full)) => {
                error(StatusCode::TOO_MANY_REQUESTS, "capacity")
            }
            Ok(Err(ServiceError::Runtime(Error::State | Error::Ambiguous))) => {
                error(StatusCode::CONFLICT, "state_or_ambiguous")
            }
            Ok(Err(ServiceError::Invalid | ServiceError::Runtime(Error::Invalid))) => {
                error(StatusCode::BAD_REQUEST, "invalid")
            }
            // Acceptance may have committed: browser MUST preserve the same key.
            _ => error(StatusCode::SERVICE_UNAVAILABLE, "unconfirmed"),
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ScriptRequest {
    MockReport { scenario: atomos_tasks::local::MockScenario },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BrowserRequest {
    Tool(atomos_tools::Request),
    Script(ScriptRequest),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    key: String,
    goal: String,
    #[serde(default)]
    request: Option<BrowserRequest>,
    #[serde(default)]
    scope: Option<String>,
}

pub async fn serve<B>(app: Arc<App>, req: Request<B>) -> Reply
where
    B: Body<Data = Bytes> + Send + 'static,
    B::Error: Send + Sync + std::error::Error + 'static,
{
    let mut r = route(app, req).await;
    for (key,value) in [
        ("cache-control","no-store"),("x-content-type-options","nosniff"),("referrer-policy","no-referrer"),
        ("content-security-policy","default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"),
        ("x-frame-options","DENY"),("permissions-policy","camera=(), microphone=(), geolocation=()"),
        ("strict-transport-security","max-age=31536000"),
    ] { r.headers_mut().insert(hyper::header::HeaderName::from_static(key),header::HeaderValue::from_static(value)); }
    r
}
async fn route<B>(app: Arc<App>, req: Request<B>) -> Reply
where
    B: Body<Data = Bytes> + Send + 'static,
    B::Error: Send + Sync + std::error::Error + 'static,
{
    let (parts, body) = req.into_parts();
    let h = &parts.headers;
    let method = &parts.method;
    let path = parts.uri.path();
    if one(h, "host") != Some(app.config.host.as_str())
        || parts.uri.authority().is_some()
        || h.contains_key("forwarded")
        || h.contains_key("x-forwarded-for")
        || h.contains_key("x-forwarded-host")
        || h.contains_key("x-forwarded-proto")
    {
        return error(StatusCode::FORBIDDEN, "host");
    }
    let origin = app.config.origin();
    if h.contains_key("origin") && one(h, "origin") != Some(origin.as_str())
        || one(h, "sec-fetch-site").is_some_and(|s| s != "same-origin" && s != "none")
        || method == Method::POST && one(h, "origin") != Some(origin.as_str())
    {
        return error(StatusCode::FORBIDDEN, "origin");
    }
    if method != Method::GET && method != Method::POST {
        return error(StatusCode::METHOD_NOT_ALLOWED, "method");
    }
    if parts.uri.query().is_some() && path != "/api/events" {
        return error(StatusCode::BAD_REQUEST, "query");
    }
    if method == Method::GET {
        let asset = match path {
            "/" => Some(("text/html; charset=utf-8", include_str!("index.html"))),
            "/app.js" => Some(("text/javascript; charset=utf-8", include_str!("app.js"))),
            "/app.css" => Some(("text/css; charset=utf-8", include_str!("app.css"))),
            _ => None,
        };
        if let Some((kind, text)) = asset {
            let mut r = Response::new(Full::new(Bytes::from_static(text.as_bytes())));
            r.headers_mut()
                .insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
            return r;
        }
    }
    if path != "/api/login" {
        let Some(csrf) = app.session(h) else {
            return error(StatusCode::UNAUTHORIZED, "login_required");
        };
        if method == Method::POST && one(h, "x-atomos-csrf").is_none_or(|c| !constant_eq(c, &csrf))
        {
            return error(StatusCode::FORBIDDEN, "csrf");
        }
        if path == "/api/session" && method == Method::GET {
            return reply(
                StatusCode::OK,
                json!({"csrf":csrf,"scope":app.scope,"synthetic":app.config.tools.is_none(),"mode":if app.config.tools.is_some() {"local workspace"} else {"synthetic fixture"},"learning":"unavailable","tools":if app.config.tools.is_some() {"bounded files"}else{"unavailable"},"model":"unavailable","approvals":"unavailable"}),
            );
        }
        if path == "/api/logout" && method == Method::POST {
            if let Ok(mut s) = app.security.lock() {
                if let Some(id) = cookie(h) {
                    s.sessions.retain(|s| !constant_eq(&s.id, id));
                }
            }
            let mut r = reply(StatusCode::OK, json!({"logged_out":true}));
            r.headers_mut().insert(
                header::SET_COOKIE,
                header::HeaderValue::from_static(
                    "__Host-atomos=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0",
                ),
            );
            return r;
        }
    }
    if method == Method::GET {
        if path == "/api/events" {
            let Some(q) = parts.uri.query().and_then(|q| q.strip_prefix("after=")) else {
                return error(StatusCode::BAD_REQUEST, "cursor");
            };
            let Ok(after) = q.parse::<i64>() else {
                return error(StatusCode::BAD_REQUEST, "cursor");
            };
            return app.command(Command::Events { after, limit: 64 }).await;
        }
        if let Some(id) = path.strip_prefix("/api/task/").and_then(|s|s.strip_suffix("/result")).and_then(|s|s.parse::<i64>().ok()).filter(|id|*id>0) {
            if app.config.tools.is_none() { return error(StatusCode::NOT_FOUND,"route"); }
            return app.command(Command::Result(id)).await;
        }
        if let Some(id) = path
            .strip_prefix("/api/task/")
            .and_then(|p| p.strip_suffix("/actions"))
            .and_then(|id| id.parse::<i64>().ok())
            .filter(|id| *id > 0)
        {
            return app.command(Command::Actions(id)).await;
        }
        if let Some(id) = path
            .strip_prefix("/api/task/")
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|id| *id > 0)
        {
            return app.command(Command::Status(id)).await;
        }
        return error(StatusCode::NOT_FOUND, "route");
    }
    if one(h, "content-type") != Some("application/json") {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "json_required");
    }
    if one(h, "content-length").is_some_and(|v| v.parse::<usize>().map_or(true, |n| n > 53248)) {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "body");
    }
    let bytes =
        match tokio::time::timeout(Duration::from_secs(3), Limited::new(body, 53248).collect())
            .await
        {
            Ok(Ok(b)) => Zeroizing::new(b.to_bytes().to_vec()),
            _ => return error(StatusCode::BAD_REQUEST, "body"),
        };
    if path == "/api/login" {
        let Ok(login) = serde_json::from_slice::<Login>(&bytes) else {
            return error(StatusCode::BAD_REQUEST, "login");
        };
        let Ok(_permit) = app.login_slot.try_acquire() else {
            return error(StatusCode::TOO_MANY_REQUESTS, "login_busy");
        };
        {
            let Ok(mut s) = app.security.lock() else {
                return error(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
            };
            s.attempts.retain(|t| t.elapsed() < Duration::from_secs(60));
            if s.attempts.len() >= 5 {
                return error(StatusCode::TOO_MANY_REQUESTS, "login_rate");
            }
            s.attempts.push_back(Instant::now());
        }
        if !auth::valid(&login, &app.config.owner) {
            return error(StatusCode::UNAUTHORIZED, "login_failed");
        }
        #[cfg(test)]
        let accepted = if let Some(check) = app.login_override {
            check(&login.username, &login.password)
        } else {
            auth::authenticate(&login).await
        };
        #[cfg(not(test))]
        let accepted = auth::authenticate(&login).await;
        if !accepted {
            return error(StatusCode::UNAUTHORIZED, "login_failed");
        }
        let (Ok(id), Ok(csrf)) = (random(), random()) else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
        };
        let Ok(mut s) = app.security.lock() else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
        };
        s.sessions.retain(|s| s.expires > Instant::now());
        if let Some(old) = cookie(h) {
            s.sessions.retain(|s| !constant_eq(&s.id, old));
        }
        if s.sessions.len() >= 4 {
            s.sessions.pop_front();
        }
        s.sessions.push_back(Session {
            id: id.clone(),
            csrf: csrf.clone(),
            expires: Instant::now() + Duration::from_secs(900),
        });
        let mut r = reply(StatusCode::OK, json!({"csrf":csrf,"synthetic":app.config.tools.is_none()}));
        let Ok(cookie) = header::HeaderValue::from_str(&format!(
            "__Host-atomos={id}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=900"
        )) else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
        };
        r.headers_mut().insert(header::SET_COOKIE, cookie);
        return r;
    }
    if path == "/api/tasks" {
        let Ok(v) = serde_json::from_slice::<Submission>(&bytes) else {
            return error(StatusCode::BAD_REQUEST, "submission");
        };
        let command = if app.config.tools.is_some() {
            if v.scope != app.scope { return error(StatusCode::CONFLICT,"workspace_changed"); }
            let Some(request) = v.request else {return error(StatusCode::BAD_REQUEST,"tool_required");};
            match request {
                BrowserRequest::Tool(request) => Command::LocalSubmit {
                    key: v.key, goal: v.goal, request,
                },
                BrowserRequest::Script(ScriptRequest::MockReport { scenario }) => Command::MockReport {
                    key: v.key, goal: v.goal, scenario,
                },
            }
        } else {
            if v.request.is_some() || v.scope.is_some() {return error(StatusCode::BAD_REQUEST,"tools_unavailable");}
            Command::Submit {key:v.key,goal:v.goal}
        };
        return app.command(command).await;
    }
    if bytes.as_slice() != b"{}" {
        return error(StatusCode::BAD_REQUEST, "empty_object_required");
    }
    if let Some(tail) = path.strip_prefix("/api/task/") {
        if let Some((id, action)) = tail.split_once('/') {
            if let Ok(id) = id.parse::<i64>() {
                if id > 0 {
                    match action {
                        "cancel" => return app.command(Command::Cancel(id)).await,
                        "resume" => return app.command(Command::Resume(id)).await,
                        _ => {}
                    }
                }
            }
        }
    }
    error(StatusCode::NOT_FOUND, "route")
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
