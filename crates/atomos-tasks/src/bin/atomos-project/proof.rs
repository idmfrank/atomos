//! One bounded, read-only request to the separately selected sample worker.
use super::{check, Locked, Result};
use crate::selected::{canonical, private};
use atomos_tools::digest;
use rustix::net::{self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    net::Shutdown,
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    project_scope: String,
    workspace_scope: String,
    root: PathBuf,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Proof {
    verifier: String,
    task: i64,
    completed_ms: i64,
    pub(super) checked_ms: i64,
    binding: String,
    pub(super) source: String,
    pub(super) expected: u32,
    pub(super) received: u32,
    pub(super) failed: bool,
}

pub(super) fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(super) fn source(scope: &str, key: &str) -> Result<String> {
    check(hex(scope, 64) && hex(key, 32))?;
    Ok(digest(format!("sample-v1:{scope}:{key}").as_bytes()))
}

impl Proof {
    pub(super) fn validate(&self) -> Result<()> {
        check(
            self.verifier == "sample-report-v1"
                && self.task > 0
                && self.completed_ms > 0
                && self.checked_ms >= self.completed_ms
                && hex(&self.binding, 64)
                && hex(&self.source, 64)
                && self.expected == 12
                && self.received == 9
                && self.failed,
        )
    }
    pub(super) fn confirms(mut self, saved: &Self) -> bool {
        if self.checked_ms < saved.checked_ms {
            return false;
        }
        self.checked_ms = saved.checked_ms;
        self == *saved
    }
}

pub(super) fn fetch(locked: &Locked, scope: &str, key: &str) -> Result<Proof> {
    let expected = source(scope, key)?;
    let mut bytes = Vec::new();
    private(Path::new("evidence.json"), locked.uid, 1024)?
        .take(1025)
        .read_to_end(&mut bytes)?;
    check(bytes.len() <= 1024 && bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'))?;
    let pin: Pin = serde_json::from_slice(&bytes)?;
    check(pin.project_scope == locked.selection.scope && pin.workspace_scope == scope)?;
    let m = canonical(&pin.root, locked.uid)?;
    check(
        !pin.root.starts_with(&locked.selection.root)
            && !locked.selection.root.starts_with(&pin.root),
    )?;
    let dir = fs::File::open(&pin.root)?;
    let opened = dir.metadata()?;
    check(m.ino() == opened.ino() && m.dev() == opened.dev())?;
    // A pinned directory handle also avoids the Unix socket path length limit.
    let path = format!("/proc/self/fd/{}/worker.sock", dir.as_raw_fd());
    let socket = fs::symlink_metadata(&path)?;
    check(
        socket.file_type().is_socket()
            && socket.uid() == locked.uid
            && socket.mode() & 0o7777 == 0o600,
    )?;
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    net::connect(&fd, &SocketAddrUnix::new(path.as_str())?)?;
    check(net::sockopt::socket_peercred(&fd)?.uid.as_raw() == locked.uid)?;
    let mut stream = UnixStream::from(fd);
    let end = Instant::now() + Duration::from_secs(3);
    let request = serde_json::to_vec(&json!({"op":"report_proof","scope":scope,"key":key}))?;
    // A full queue or a short write leaves the check unconfirmed.
    check(stream.write(&request)? == request.len())?;
    stream.shutdown(Shutdown::Write)?;
    stream.set_nonblocking(false)?;
    let mut buf = [0u8; 1025];
    let mut used = 0;
    loop {
        stream.set_read_timeout(Some(end.saturating_duration_since(Instant::now())))?;
        let n = stream.read(&mut buf[used..])?;
        if n == 0 {
            break;
        }
        used += n;
        check(used <= 1024)?;
    }
    check(buf[0] == b'{')?;
    let proof: Proof = serde_json::from_slice(&buf[..used])?;
    proof.validate()?;
    check(proof.source == expected)?;
    Ok(proof)
}
