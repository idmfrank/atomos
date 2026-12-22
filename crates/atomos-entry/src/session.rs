use super::{hostname, Error};
use std::{
    collections::VecDeque,
    process::Stdio,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::{io::AsyncWriteExt, process::Command};
use zeroize::Zeroizing;

const IDLE: Duration = Duration::from_secs(30 * 60);
const LIFETIME: Duration = Duration::from_secs(8 * 3600);
const WINDOW: Duration = Duration::from_secs(60);
const COOKIE: &str = "__Host-atomos";
const HELPER: &str = "/usr/libexec/atomos-entry-pam";

#[cfg_attr(not(feature = "browser-session"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Owner,
    Instance,
    Codex,
}

#[derive(Default)]
pub(super) struct Request<'a> {
    pub ready: bool,
    pub asset: Option<super::page::Asset>,
    pub length: usize,
    avatar: Option<Icon>,
    chat: bool,
    control: bool,
    login: bool,
    logout: bool,
    project: Option<&'a str>,
    user: Option<&'a str>,
    cookie: Option<&'a str>,
    csrf: Option<&'a str>,
}

impl<'a> Request<'a> {
    pub fn parse(bytes: &'a [u8], host: &str) -> Result<Self, Error> {
        if bytes.windows(2).any(|w| w[1] == b'\n' && w[0] != b'\r') {
            return Err(Error::Denied);
        }
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut request = httparse::Request::new(&mut headers);
        if request.parse(bytes) != Ok(httparse::Status::Complete(bytes.len())) {
            return Err(Error::Denied);
        }
        let mut r = Self::default();
        match bytes.split(|b| *b == b'\r').next() {
            Some(b"GET /ready HTTP/1.1") => r.ready = true,
            #[cfg(feature = "offline-chat")]
            Some(b"POST /chat HTTP/1.1") => r.chat = true,
            #[cfg(feature = "browser-session")]
            Some(b"POST /chat-session HTTP/1.1") => r.control = true,
            Some(b"POST /login HTTP/1.1") => r.login = true,
            #[cfg(feature = "browser-session")]
            Some(b"GET /owner-icon HTTP/1.1") => r.avatar = Some(Icon::Owner),
            #[cfg(feature = "browser-session")]
            Some(b"GET /instance-icon HTTP/1.1") => r.avatar = Some(Icon::Instance),
            #[cfg(feature = "browser-session")]
            Some(b"GET /codex-icon HTTP/1.1") => r.avatar = Some(Icon::Codex),
            Some(b"GET /session HTTP/1.1") => (),
            Some(b"POST /logout HTTP/1.1") => r.logout = true,
            Some(line) => r.asset = Some(super::page::Asset::parse(line)?),
            None => return Err(Error::Denied),
        }
        let mut authority = None;
        let mut origin = None;
        let mut length = None;
        let mut content_type = None;
        let mut cookies = None;
        for header in request.headers.iter() {
            let slot = match header.name.to_ascii_lowercase().as_str() {
                "host" => &mut authority,
                "origin" => &mut origin,
                "content-length" => &mut length,
                "content-type" => &mut content_type,
                "cookie" => &mut cookies,
                "x-atomos-project" => &mut r.project,
                "x-atomos-user" => &mut r.user,
                "x-atomos-csrf" => &mut r.csrf,
                "transfer-encoding" | "content-encoding" | "expect" | "upgrade" => {
                    return Err(Error::Denied)
                }
                _ => continue,
            };
            let value = std::str::from_utf8(header.value).map_err(|_| Error::Denied)?;
            if slot.replace(value).is_some() {
                return Err(Error::Denied);
            }
        }
        if authority != Some(host) && authority != Some(&format!("{host}:443")) {
            return Err(Error::Denied);
        }
        if origin.is_some_and(|v| hostname(v) != Ok(host))
            || ((r.login || r.logout || r.chat || r.control) && origin.is_none())
        {
            return Err(Error::Denied);
        }
        if r.login || r.chat || r.control {
            let (limit, mime) = if r.chat {
                (4096, "application/json")
            } else if r.control {
                (1100, "application/octet-stream")
            } else {
                (512, "application/octet-stream")
            };
            let raw = length.ok_or(Error::Denied)?;
            r.length = raw.parse().map_err(|_| Error::Denied)?;
            if !(1..=limit).contains(&r.length)
                || raw != r.length.to_string()
                || content_type != Some(mime)
            {
                return Err(Error::Denied);
            }
        } else if length.is_some() && !(r.logout && length == Some("0")) {
            return Err(Error::Denied);
        }
        if !r.ready {
            for pair in cookies.unwrap_or("").split(';') {
                if let Some((COOKIE, value)) = pair.trim().split_once('=') {
                    if r.cookie.replace(value).is_some() {
                        return Err(Error::Denied);
                    }
                }
            }
        }
        Ok(r)
    }
}

struct Session {
    id: Zeroizing<String>,
    csrf: Zeroizing<String>,
    #[cfg(feature = "browser-session")]
    binding: Zeroizing<String>,
    created: Instant,
    last: Instant,
}

fn token() -> Result<Zeroizing<String>, Error> {
    use std::fmt::Write;
    let mut random = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *random).map_err(|_| Error::Denied)?;
    let mut out = Zeroizing::new(String::with_capacity(64));
    for byte in random.iter() {
        write!(out, "{byte:02x}").map_err(|_| Error::Denied)?;
    }
    Ok(out)
}

fn matches(secret: &str, input: Option<&str>) -> bool {
    input.is_some_and(|s| bool::from(secret.as_bytes().ct_eq(s.as_bytes())))
}

fn response(code: &str, body: &str, cookie: Option<&str>) -> Zeroizing<Vec<u8>> {
    use std::io::Write;
    let mut out = Zeroizing::new(Vec::with_capacity(512));
    write!(out,"HTTP/1.1 {code}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",body.len()).unwrap();
    if let Some(value) = cookie {
        let expiry = if value.is_empty() { "; Max-Age=0" } else { "" };
        write!(
            out,
            "Set-Cookie: {COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Strict{expiry}\r\n"
        )
        .unwrap();
    }
    write!(out, "\r\n{body}").unwrap();
    out
}

// Use only fixed root-managed files for the three roles. The
// authenticated browser never supplies a path or account selector.
#[cfg(feature = "browser-session")]
fn workspace_icon(icon: Icon, owner: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    use std::{io::Read, os::unix::fs::MetadataExt, path::Path};
    if owner.starts_with('.') || owner.contains('/') {
        return Err(Error::Denied);
    }
    let (directory, name, limit) = match icon {
        Icon::Owner => ("/var/lib/AccountsService/icons", owner, 524288),
        Icon::Instance => (
            "/usr/local/share/atomos/icons",
            "instance.png",
            3 * 1024 * 1024,
        ),
        Icon::Codex => ("/usr/local/share/atomos/icons", "codex.png", 524288),
    };
    let dir = Path::new(directory);
    for p in dir.ancestors() {
        let m = p.symlink_metadata().map_err(|_| Error::Denied)?;
        if !m.is_dir()
            || m.uid() != 0
            || m.mode() & 0o002 != 0
            || (m.mode() & 0o020 != 0 && m.gid() != 0)
        {
            return Err(Error::Denied);
        }
    }
    let path = dir.join(name);
    let meta = path.symlink_metadata().map_err(|_| Error::Denied)?;
    if !meta.is_file()
        || meta.uid() != 0
        || meta.mode() & 0o022 != 0
        || meta.nlink() != 1
        || meta.len() > limit
    {
        return Err(Error::Denied);
    }
    let mut data = Zeroizing::new(Vec::new());
    let file = std::fs::File::open(path).map_err(|_| Error::Denied)?;
    let opened = file.metadata().map_err(|_| Error::Denied)?;
    if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
        return Err(Error::Denied);
    }
    file.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| Error::Denied)?;
    if data.len() as u64 != meta.len()
        || !data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        || data.len() < 24
    {
        return Err(Error::Denied);
    }
    for size in data[16..24].chunks_exact(4) {
        if !(1..=2048).contains(&u32::from_be_bytes(
            size.try_into().map_err(|_| Error::Denied)?,
        )) {
            return Err(Error::Denied);
        }
    }
    let mut out=Zeroizing::new(format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nCache-Control: private, no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n",data.len()).into_bytes());
    out.extend_from_slice(&data);
    Ok(out)
}

pub(super) struct Sessions {
    owner: String,
    project: String,
    #[cfg(feature = "offline-chat")]
    pub bridge: Option<super::chat::Bridge>,
    current: Option<Session>,
    attempts: VecDeque<Instant>,
    #[cfg(test)]
    pub synthetic: bool,
    #[cfg(feature = "browser-session")]
    pub controls: bool,
}

impl Sessions {
    pub fn chat_enabled(&self) -> bool {
        #[cfg(feature = "offline-chat")]
        {
            self.bridge.is_some()
        }
        #[cfg(not(feature = "offline-chat"))]
        {
            false
        }
    }

    pub fn new(owner: &str, project: &str) -> Result<Self, Error> {
        for id in [owner, project] {
            if !(1..=64).contains(&id.len())
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            {
                return Err(Error::Denied);
            }
        }
        Ok(Self {
            owner: owner.into(),
            project: project.into(),
            #[cfg(feature = "offline-chat")]
            bridge: None,
            current: None,
            attempts: VecDeque::new(),
            #[cfg(test)]
            synthetic: false,
            #[cfg(feature = "browser-session")]
            controls: false,
        })
    }

    fn admit(&mut self, now: Instant) -> bool {
        self.attempts.retain(|t| now.duration_since(*t) < WINDOW);
        if self.attempts.len() >= 5 {
            return false;
        }
        self.attempts.push_back(now);
        true
    }

    async fn authenticate(&self, password: &[u8]) -> bool {
        #[cfg(test)]
        if self.synthetic {
            return password == b"sample secret";
        }
        pam(&self.owner, password).await.unwrap_or(false)
    }

    pub async fn handle(
        &mut self,
        req: &Request<'_>,
        body: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Error> {
        let denied = || response("403 Forbidden", "", None);
        if req.avatar.is_none() && req.project != Some(self.project.as_str()) {
            return Ok(denied());
        }
        if req.login {
            let password = body;
            if !self.admit(Instant::now())
                || req.user != Some(self.owner.as_str())
                || password.is_empty()
                || password.contains(&0)
                || !self.authenticate(password).await
            {
                return Ok(denied());
            }
            let id = token()?;
            let csrf = token()?;
            let reply = response("200 OK", &csrf, Some(&id));
            let now = Instant::now();
            self.current = Some(Session {
                id,
                csrf,
                #[cfg(feature = "browser-session")]
                binding: token()?,
                created: now,
                last: now,
            });
            return Ok(reply);
        }
        let now = Instant::now();
        let Some(session) = self.current.as_mut() else {
            return Ok(denied());
        };
        if now.duration_since(session.created) >= LIFETIME
            || now.duration_since(session.last) >= IDLE
        {
            self.current = None;
            return Ok(denied());
        }
        if !matches(&session.id, req.cookie) {
            return Ok(denied());
        }
        #[cfg(feature = "browser-session")]
        if let Some(icon) = req.avatar {
            if !self.bridge.as_ref().is_some_and(|b| b.workspace) {
                return Ok(denied());
            }
            #[cfg(test)]
            if self.synthetic {
                return Ok(denied());
            }
            return Ok(workspace_icon(icon, &self.owner).unwrap_or_else(|_| denied()));
        }
        #[cfg(feature = "browser-session")]
        if req.control {
            let Some(bridge) = &self.bridge else {
                return Ok(denied());
            };
            if !self.controls || !matches(&session.csrf, req.csrf) || req.user.is_some() {
                return Ok(denied());
            }
            return Ok(match bridge.control(&session.binding, body).await {
                Ok(reply) => {
                    session.last = now;
                    response("200 OK", &reply, None)
                }
                Err(_) => response("409 Conflict", "", None),
            });
        }
        #[cfg(feature = "offline-chat")]
        if req.chat {
            let Some(bridge) = &self.bridge else {
                return Ok(denied());
            };
            if !matches(&session.csrf, req.csrf) || req.user.is_some() {
                return Ok(denied());
            }
            return Ok(match bridge.request(body).await {
                Ok(json) => {
                    session.last = now;
                    response("200 OK", &json, None)
                }
                Err(_) => response("409 Conflict", "", None),
            });
        }
        if req.logout {
            if !matches(&session.csrf, req.csrf) {
                return Ok(denied());
            }
            self.current = None;
            return Ok(response("200 OK", "", Some("")));
        }
        session.last = now;
        Ok(response("200 OK", &session.csrf, None))
    }
}

async fn pam(owner: &str, password: &[u8]) -> std::io::Result<bool> {
    let mut child = Command::new(HELPER)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut pipe = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    pipe.write_all(owner.as_bytes()).await?;
    pipe.write_all(b"\n").await?;
    pipe.write_all(password).await?;
    drop(pipe);
    Ok(child.wait().await?.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "browser-session")]
    #[tokio::test]
    async fn private_icon_routes_are_fixed_and_require_a_session() {
        let mut sessions = Sessions::new("owner", "project").unwrap();
        for (path, expected) in [
            ("owner-icon", Icon::Owner),
            ("instance-icon", Icon::Instance),
            ("codex-icon", Icon::Codex),
        ] {
            let wire = format!("GET /{path} HTTP/1.1\r\nHost: entry.example.invalid\r\n\r\n");
            let req = Request::parse(wire.as_bytes(), "entry.example.invalid").unwrap();
            assert!(req.avatar == Some(expected));
            assert!(sessions
                .handle(&req, b"")
                .await
                .unwrap()
                .starts_with(b"HTTP/1.1 403"));
        }
        for path in [
            "instance-icon?name=owner",
            "codex-icon/extra",
            "owner-icon/../file",
        ] {
            let wire = format!("GET /{path} HTTP/1.1\r\nHost: entry.example.invalid\r\n\r\n");
            assert!(Request::parse(wire.as_bytes(), "entry.example.invalid").is_err());
        }
    }

    #[test]
    fn login_window_is_bounded_even_at_the_boundary() {
        let mut s = Sessions::new("owner", "project").unwrap();
        let now = Instant::now();
        for _ in 0..5 {
            assert!(s.admit(now));
        }
        assert!(!s.admit(now + WINDOW - Duration::from_millis(1)));
        assert!(s.admit(now + WINDOW));
        assert_eq!(s.attempts.len(), 1);
    }

    #[tokio::test]
    async fn idle_and_absolute_expiry_revoke_even_a_correct_cookie() {
        let mut s = Sessions::new("owner", "project").unwrap();
        let req = Request {
            project: Some("project"),
            cookie: Some("current"),
            ..Request::default()
        };
        for (age, idle) in [(IDLE, IDLE), (LIFETIME, Duration::ZERO)] {
            let now = Instant::now();
            s.current = Some(Session {
                id: Zeroizing::new("current".into()),
                csrf: token().unwrap(),
                #[cfg(feature = "browser-session")]
                binding: token().unwrap(),
                created: now - age,
                last: now - idle,
            });
            let response = s.handle(&req, b"").await.unwrap();
            assert!(response.starts_with(b"HTTP/1.1 403"));
            assert!(s.current.is_none());
        }
    }
}
