//! Narrow service authority. Root policy, not task text, selects executable/unit.
use crate::{digest, Error, Request, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::AsFd,
        unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub const POLICY: &str = "managed-service-v1";
const LIMIT: usize = 16384;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Client {
    pub socket: PathBuf,
    pub policy: String,
}
impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServiceClient(<private>)")
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub name: String,
    pub uid: u32,
    pub executable: PathBuf,
    pub args: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub socket: PathBuf,
    pub uid: u32,
    pub gid: u32,
    pub services: Vec<Registration>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub service: String,
    pub active: bool,
    pub status: String,
    pub invocation: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    policy: String,
    request: Request,
    created_ms: u128,
}
pub fn name(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|b| b.is_ascii_lowercase())
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn action(s: &str) -> bool {
    matches!(s, "inspect" | "start" | "stop" | "restart")
}
fn safe_path(p: &Path) -> bool {
    p.is_absolute()
        && p.to_str().is_some_and(|s| {
            s.len() < 256
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
        })
        && !p.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir | std::path::Component::CurDir
            )
        })
}
fn root_file(p: &Path, max: u64) -> Result<Vec<u8>> {
    if !safe_path(p) || p.canonicalize()? != p {
        return Err(Error::Denied);
    }
    let mut ancestor = p.parent();
    while let Some(a) = ancestor {
        let m = fs::metadata(a)?;
        if m.uid() != 0 || m.mode() & 0o022 != 0 {
            return Err(Error::Denied);
        }
        ancestor = a.parent();
    }
    let m = fs::symlink_metadata(p)?;
    if !m.is_file() || m.uid() != 0 || m.nlink() != 1 || m.mode() & 0o6022 != 0 || m.len() > max {
        return Err(Error::Denied);
    }
    let mut bytes = Vec::new();
    fs::File::open(p)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(Error::Capacity);
    }
    Ok(bytes)
}
impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        if rustix::process::getuid().as_raw() != 0 {
            return Err(Error::Denied);
        }
        let c: Self =
            serde_json::from_slice(&root_file(path, LIMIT as u64)?).map_err(|_| Error::Invalid)?;
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> Result<()> {
        if self.uid == 0
            || self.gid == 0
            || !safe_path(&self.socket)
            || !self.socket.starts_with("/run/atomos-admin")
            || self.services.is_empty()
            || self.services.len() > 16
        {
            return Err(Error::Invalid);
        }
        let mut names = std::collections::HashSet::new();
        let mut uids = std::collections::HashSet::new();
        for s in &self.services {
            if !name(&s.name)
                || !names.insert(&s.name)
                || !uids.insert(s.uid)
                || s.uid == 0
                || s.uid == self.uid
                || !safe_path(&s.executable)
                || s.args.len() > 16
                || s.args.iter().any(|a| {
                    a.is_empty()
                        || a.len() > 256
                        || !a
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"/._=-".contains(&b))
                })
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
    pub fn binding(&self) -> Result<String> {
        let mut data = serde_json::to_vec(self).map_err(|_| Error::Invalid)?;
        data.extend(POLICY.as_bytes());
        // A privileged-broker upgrade also changes the authority binding,
        // even if the registry and registered service bytes stay identical.
        data.extend(digest(&root_file(&std::env::current_exe()?, 16 * 1024 * 1024)?).as_bytes());
        for s in &self.services {
            data.extend(digest(&root_file(&s.executable, 16 * 1024 * 1024)?).as_bytes());
        }
        Ok(digest(&data))
    }
    pub fn unit(s: &Registration) -> String {
        format!("atomos-managed-{}.service", s.name)
    }
    pub fn render(s: &Registration) -> String {
        // No dependencies, sockets, environment files, pre/post hooks or
        // privileged service identity can be supplied by a request.
        format!("[Unit]\nDescription=AtomOS managed local service\nDefaultDependencies=no\nRefuseManualStop=no\n\n[Service]\nType=exec\nUser={}\nGroup={}\nExecStart={} {}\nRestart=no\nTimeoutStartSec=2s\nTimeoutStopSec=2s\nKillMode=control-group\nSendSIGKILL=yes\nNoNewPrivileges=yes\nCapabilityBoundingSet=\nAmbientCapabilities=\nPrivateNetwork=yes\nRestrictAddressFamilies=none\nIPAddressDeny=any\nPrivateTmp=yes\nPrivateDevices=yes\nProtectSystem=strict\nProtectHome=yes\nInaccessiblePaths=/run /var /etc/ssh /etc/shadow /etc/gshadow\nProtectKernelTunables=yes\nProtectKernelModules=yes\nProtectKernelLogs=yes\nProtectControlGroups=yes\nProtectClock=yes\nProtectHostname=yes\nRestrictNamespaces=yes\nRestrictSUIDSGID=yes\nRestrictRealtime=yes\nLockPersonality=yes\nSystemCallArchitectures=native\nSystemCallFilter=@system-service\nSystemCallFilter=~@network-io socket socketpair io_uring_setup io_uring_enter io_uring_register @mount @reboot @swap @module @raw-io @debug\nUMask=0077\nTasksMax=32\nMemoryMax=64M\nCPUQuota=25%\nLimitNOFILE=64\nLimitCORE=0\nStandardInput=null\nStandardOutput=null\nStandardError=null\n", s.uid,s.uid,s.executable.display(),s.args.join(" "))
    }
    fn registered(&self, n: &str) -> Result<&Registration> {
        self.services
            .iter()
            .find(|s| s.name == n)
            .ok_or(Error::Denied)
    }
}
// A service can cause external I/O by reading a remote mount even when
// it cannot create a socket. Initially require a wholly local mount view.
// Root mount changes remain trusted administration, not task authority.
fn validate_mounts(text: &str) -> Result<()> {
    if text.len() > 1048576 || text.is_empty() {
        return Err(Error::Capacity);
    }
    for line in text.lines() {
        let (_, tail) = line.split_once(" - ").ok_or(Error::Invalid)?;
        let kind = tail.split_ascii_whitespace().next().ok_or(Error::Invalid)?;
        if !matches!(
            kind,
            "ext4"
                | "xfs"
                | "btrfs"
                | "vfat"
                | "tmpfs"
                | "devtmpfs"
                | "proc"
                | "sysfs"
                | "devpts"
                | "mqueue"
                | "cgroup"
                | "cgroup2"
                | "securityfs"
                | "pstore"
                | "debugfs"
                | "tracefs"
                | "configfs"
                | "fusectl"
                | "efivarfs"
                | "hugetlbfs"
                | "nsfs"
                | "binfmt_misc"
                | "bpf"
                | "selinuxfs"
                | "ramfs"
                | "squashfs"
        ) {
            // Kernel filesystem class only, never a mount path/source.
            let class = if kind.len() <= 32
                && kind
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            {
                kind
            } else {
                "unlisted"
            };
            eprintln!("Broker startup: rejected filesystem class ({class}).");
            return Err(Error::Denied);
        }
    }
    Ok(())
}
pub fn check_mounts() -> Result<()> {
    let mut text = String::new();
    fs::File::open("/proc/self/mountinfo")?
        .take(1048577)
        .read_to_string(&mut text)?;
    validate_mounts(&text)
}
fn bounded(cmd: &mut Command) -> Result<String> {
    let mut c = cmd
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| {
        let mut out = c.stdout.take().ok_or(Error::Io)?;
        let flags = rustix::fs::fcntl_getfl(&out)?;
        rustix::fs::fcntl_setfl(&out, flags | rustix::fs::OFlags::NONBLOCK)?;
        let until = Instant::now() + Duration::from_secs(3);
        let mut bytes = Vec::new();
        loop {
            let mut b = [0; 1024];
            loop {
                match out.read(&mut b) {
                    Ok(0) => break,
                    Ok(n) => {
                        bytes.extend_from_slice(&b[..n]);
                        if bytes.len() > LIMIT {
                            return Err(Error::Capacity);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => return Err(Error::Io),
                }
            }
            if let Some(status) = c.try_wait()? {
                if !status.success() {
                    return Err(Error::Unconfirmed);
                }
                return String::from_utf8(bytes).map_err(|_| Error::Invalid);
            }
            if Instant::now() >= until {
                return Err(Error::Deadline);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    })();
    let _ = c.kill();
    let _ = c.wait();
    result
}
fn ctl(args: &[&str]) -> Result<String> {
    bounded(
        Command::new("/usr/bin/systemctl")
            .args(["--system", "--no-pager", "--no-ask-password"])
            .args(args),
    )
}
fn properties(unit: &str) -> Result<std::collections::HashMap<String, String>> {
    let text=ctl(&["show","--all",unit,"--property=Id,Names,LoadState,ActiveState,SubState,InvocationID,NeedDaemonReload,DropInPaths,FragmentPath,TriggeredBy,User,Group,PrivateNetwork,NoNewPrivileges,ProtectSystem,ProtectHome,MainPID,Job"])?;
    let mut map = std::collections::HashMap::new();
    for l in text.lines() {
        let (k, v) = l.split_once('=').ok_or(Error::Invalid)?;
        if map.insert(k.to_owned(), v.to_owned()).is_some() {
            return Err(Error::Invalid);
        }
    }
    Ok(map)
}
fn idle_job(value: Option<&str>) -> bool {
    matches!(value, Some("" | "0"))
}
fn checked(c: &Config, s: &Registration) -> Result<State> {
    let unit = Config::unit(s);
    let path = PathBuf::from("/etc/systemd/system").join(&unit);
    if root_file(&path, LIMIT as u64)? != Config::render(s).as_bytes() {
        eprintln!("Broker request: installed definition mismatch.");
        return Err(Error::Denied);
    }
    // Recheck admitted executable ownership/content before every operation.
    let _ = c.binding()?;
    let p = properties(&unit)?;
    for (k, v) in [
        ("Id", unit.as_str()),
        ("Names", unit.as_str()),
        ("LoadState", "loaded"),
        ("NeedDaemonReload", "no"),
        ("DropInPaths", ""),
        ("FragmentPath", path.to_str().ok_or(Error::Invalid)?),
        ("TriggeredBy", ""),
        ("User", &s.uid.to_string()),
        ("Group", &s.uid.to_string()),
        ("PrivateNetwork", "yes"),
        ("NoNewPrivileges", "yes"),
        ("ProtectSystem", "strict"),
        ("ProtectHome", "yes"),
    ] {
        if p.get(k).map(String::as_str) != Some(v) {
            let presence = match p.get(k) {
                None => "missing",
                Some(s) if s.is_empty() => "empty",
                _ => "nonempty",
            };
            eprintln!("Broker request: property {k} mismatch ({presence}).");
            return Err(Error::Denied);
        }
    }
    if !idle_job(p.get("Job").map(String::as_str)) {
        eprintln!("Broker request: pending or missing job state.");
        return Err(Error::Denied);
    }
    let active = match p.get("ActiveState").map(String::as_str) {
        Some("active") if p.get("SubState").map(String::as_str) == Some("running") => true,
        Some("inactive") if p.get("SubState").map(String::as_str) == Some("dead") => false,
        Some("failed") if p.get("SubState").map(String::as_str) == Some("failed") => false,
        _ => return Err(Error::Unconfirmed),
    };
    let invocation = p.get("InvocationID").cloned().ok_or(Error::Invalid)?;
    if (active
        && (invocation.len() != 32
            || !invocation.bytes().all(|b| b.is_ascii_hexdigit())
            || p.get("MainPID")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0)
                == 0))
        || (!active
            && !invocation.is_empty()
            && (invocation.len() != 32 || !invocation.bytes().all(|b| b.is_ascii_hexdigit())))
    {
        return Err(Error::Unconfirmed);
    }
    Ok(State {
        service: s.name.clone(),
        active,
        status: p.get("ActiveState").cloned().ok_or(Error::Invalid)?,
        invocation,
    })
}
fn now_ms() -> Result<u128> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Error::Deadline)?
        .as_millis())
}
fn fresh(created: u128) -> Result<()> {
    let now = now_ms()?;
    if now < created || now - created > 4000 {
        Err(Error::Deadline)
    } else {
        Ok(())
    }
}
pub fn handle(
    c: &Config,
    policy: &str,
    request: &Request,
    created: u128,
) -> Result<serde_json::Value> {
    fresh(created)?;
    check_mounts()?;
    if c.binding()? != policy {
        eprintln!("Broker request: release/policy binding changed.");
        return Err(Error::Conflict);
    }
    let Request::Service {
        service,
        action: op,
    } = request
    else {
        return Err(Error::Denied);
    };
    if !name(service) || !action(op) {
        return Err(Error::Invalid);
    }
    let s = c.registered(service)?;
    let before = checked(c, s).map_err(|e| {
        eprintln!("Broker request: pre-action observation refused ({e:?}).");
        e
    })?;
    if op != "inspect" {
        let unit = Config::unit(s);
        fresh(created)?;
        ctl(&[op, &unit]).map_err(|e| {
            eprintln!("Broker request: manager action refused ({e:?}).");
            e
        })?;
    }
    let after = checked(c, s).map_err(|e| {
        eprintln!("Broker request: post-action observation refused ({e:?}).");
        e
    })?;
    let verified = match op.as_str() {
        "inspect" => after == before,
        "start" => {
            after.active
                && (before.active && after.invocation == before.invocation
                    || !before.active && !after.invocation.is_empty())
        }
        "stop" => !after.active && after.status == "inactive",
        "restart" => after.active && after.invocation != before.invocation,
        _ => false,
    };
    if !verified {
        return Err(Error::Unconfirmed);
    }
    Ok(
        serde_json::json!({"ok":true,"policy":POLICY,"output":{"result":"service","state":after,"action":op}}),
    )
}
pub fn exchange(c: &Client, request: &Request) -> Result<serde_json::Value> {
    exchange_inner(c, request, false)
}
pub fn exchange_isolated(c: &Client, request: &Request) -> Result<serde_json::Value> {
    exchange_inner(c, request, true)
}
fn exchange_inner(c: &Client, request: &Request, isolated: bool) -> Result<serde_json::Value> {
    if !safe_path(&c.socket)
        || !c.socket.starts_with("/run/atomos-admin")
        || c.socket.canonicalize().map_err(|e| {
            eprintln!("Service client: socket path unavailable.");
            e
        })? != c.socket
        || c.policy.len() != 64
        || !c.policy.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error::Invalid);
    }
    let m = fs::symlink_metadata(&c.socket)?;
    if !m.file_type().is_socket() || m.uid() != 0 || m.mode() & 0o007 != 0 {
        return Err(Error::Denied);
    }
    let mut s = UnixStream::connect(&c.socket).map_err(|e| {
        eprintln!("Service client: socket connection failed.");
        e
    })?;
    if rustix::net::sockopt::socket_peercred(s.as_fd())?
        .uid
        .as_raw()
        != 0
    {
        return Err(Error::Denied);
    }
    s.set_read_timeout(Some(Duration::from_secs(4)))?;
    s.set_write_timeout(Some(Duration::from_secs(1)))?;
    let bytes = serde_json::to_vec(&Wire {
        policy: c.policy.clone(),
        request: request.clone(),
        created_ms: now_ms()?,
    })
    .map_err(|_| Error::Invalid)?;
    if bytes.len() > 4096 {
        return Err(Error::Capacity);
    }
    if isolated {
        crate::isolation::restrict_channel()?;
    }
    s.write_all(&bytes).map_err(|e| {
        eprintln!("Service client: request write failed.");
        e
    })?;
    s.shutdown(std::net::Shutdown::Write).map_err(|e| {
        eprintln!("Service client: request shutdown failed.");
        e
    })?;
    let mut bytes = Vec::new();
    s.take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            eprintln!("Service client: response read failed ({:?}).", e.kind());
            e
        })?;
    if bytes.len() > LIMIT {
        return Err(Error::Capacity);
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
    if value.get("ok") != Some(&serde_json::Value::Bool(true))
        || value.get("policy").and_then(serde_json::Value::as_str) != Some(POLICY)
        || value.as_object().map(|o| o.len()) != Some(3)
    {
        return Err(Error::Unconfirmed);
    }
    Ok(value)
}
pub fn serve_one(c: &Config, mut stream: UnixStream) -> Result<()> {
    if rustix::net::sockopt::socket_peercred(stream.as_fd())?
        .uid
        .as_raw()
        != c.uid
    {
        eprintln!("Broker request: peer identity refused.");
        return Err(Error::Denied);
    }
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;
    let mut bytes = Vec::new();
    (&mut stream)
        .take(4097)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            eprintln!("Broker request: frame read failed ({:?}).", e.kind());
            e
        })?;
    if bytes.len() > 4096 {
        return Err(Error::Capacity);
    }
    let result = serde_json::from_slice::<Wire>(&bytes)
        .map_err(|_| Error::Invalid)
        .and_then(|w| handle(c, &w.policy, &w.request, w.created_ms));
    let value = result.unwrap_or_else(|error| {
        eprintln!("Broker request: frame or action refused ({error:?}).");
        serde_json::json!({"ok":false,"error":"service_refused"})
    });
    let bytes = serde_json::to_vec(&value).map_err(|_| Error::Io)?;
    stream.write_all(&bytes)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> Config {
        Config {
            socket: "/run/atomos-admin/control.sock".into(),
            uid: 1000,
            gid: 1000,
            services: vec![Registration {
                name: "fixture".into(),
                uid: 1001,
                executable: "/usr/bin/sleep".into(),
                args: vec!["infinity".into()],
            }],
        }
    }
    #[test]
    fn remote_automounted_overlay_and_unknown_filesystems_fail_closed() {
        let record = |kind: &str| format!("1 0 0:1 / / rw - {kind} fixture rw\n");
        for kind in [
            "ext4",
            "tmpfs",
            "proc",
            "cgroup2",
            "bpf",
            "selinuxfs",
            "vfat",
        ] {
            assert!(validate_mounts(&record(kind)).is_ok());
        }
        for kind in [
            "nfs",
            "nfs4",
            "cifs",
            "fuse.sshfs",
            "9p",
            "ceph",
            "autofs",
            "overlay",
            "unknown",
        ] {
            assert!(matches!(validate_mounts(&record(kind)), Err(Error::Denied)));
        }
        assert!(validate_mounts("malformed").is_err());
        assert!(validate_mounts(&"x".repeat(1048577)).is_err());
    }
    #[test]
    fn valid_client_frame_decodes_without_changing_request_or_deadline() {
        let frame = Wire {
            policy: "a".repeat(64),
            request: Request::Service {
                service: "fixture".into(),
                action: "inspect".into(),
            },
            created_ms: 1800000000000,
        };
        let bytes = serde_json::to_vec(&frame).unwrap();
        let decoded: Wire = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded.policy, frame.policy);
        assert_eq!(decoded.created_ms, frame.created_ms);
        assert!(
            matches!(decoded.request,Request::Service{service,action} if service=="fixture" && action=="inspect")
        );
    }
    #[test]
    fn absent_job_is_not_a_live_job_or_an_unsupported_property() {
        assert!(idle_job(Some("")));
        assert!(idle_job(Some("0")));
        assert!(!idle_job(None));
        for value in ["1", "12 /org/freedesktop/systemd1/job/12", "pending"] {
            assert!(!idle_job(Some(value)));
        }
    }
    #[test]
    fn expired_or_future_requests_cannot_dispatch() {
        let now = now_ms().unwrap();
        assert!(fresh(now).is_ok());
        assert!(fresh(now - 4001).is_err());
        assert!(fresh(now + 60000).is_err());
    }
    #[test]
    fn registration_is_bounded_and_separates_service_identity() {
        let mut c = config();
        assert!(c.validate().is_ok());
        c.services[0].uid = c.uid;
        assert!(c.validate().is_err());
        c.services[0].uid = 0;
        assert!(c.validate().is_err());
        c.services[0].uid = 1001;
        c.services.push(c.services[0].clone());
        assert!(c.validate().is_err());
    }
    #[test]
    fn no_unit_or_command_injection() {
        for s in [
            "ssh.service",
            "../ssh",
            "--all",
            "fixture@other",
            "reboot.target",
            "",
            "fixture;id",
        ] {
            assert!(!name(s));
        }
        for s in ["kill", "enable", "reload", "daemon-reload", "isolate"] {
            assert!(!action(s));
        }
        let mut c = config();
        c.services[0].args = vec!["%u".into()];
        assert!(c.validate().is_err());
    }
    #[test]
    fn generated_unit_has_no_egress_or_privileged_hooks() {
        let u = Config::render(&config().services[0]);
        for p in [
            "User=1001\n",
            "Group=1001\n",
            "PrivateNetwork=yes\n",
            "RestrictAddressFamilies=none\n",
            "ProtectSystem=strict\n",
            "ProtectHome=yes\n",
            "NoNewPrivileges=yes\n",
            "CapabilityBoundingSet=\n",
            "Restart=no\n",
            "DefaultDependencies=no\n",
        ] {
            assert!(u.contains(p));
        }
        for p in [
            "ExecStartPre",
            "ExecStartPost",
            "Wants=",
            "Requires=",
            "Environment=",
            "ReadWritePaths=",
        ] {
            assert!(!u.contains(p));
        }
    }
    #[test]
    fn protocol_rejects_added_authority_and_unregistered_service() {
        let c = config();
        assert!(c.registered("ssh").is_err());
        for v in [
            r#"{"policy":"x","created_ms":1,"request":{"op":"service","service":"fixture","action":"start","command":"id"}}"#,
            r#"{"policy":"x","created_ms":1,"request":{"op":"service","service":"fixture","action":"start"},"approved":true}"#,
        ] {
            assert!(serde_json::from_str::<Wire>(v).is_err());
        }
    }
}
