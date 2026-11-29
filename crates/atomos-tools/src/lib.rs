#![forbid(unsafe_code)]
//! Bounded local tool primitives. The CLI adds mandatory kernel isolation.
//! No planner or general shell/network API. The opt-in service broker mediates
//! a separate fixed catalog through root-owned policy.
pub mod isolation;
pub mod services;
mod workspace;
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
pub use workspace::{check_local_filesystem, validate_path, Limits, Workspace};

pub const MAX_FILE: usize = 8192;
pub const MAX_WIRE: usize = 65536;
pub const POLICY: &str = "local-workspace-v1";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Invalid,
    Denied,
    Missing,
    Conflict,
    Capacity,
    Cancelled,
    Deadline,
    Unsupported,
    Io,
    Unconfirmed,
}
pub type Result<T> = std::result::Result<T, Error>;
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}
impl From<rustix::io::Errno> for Error {
    fn from(e: rustix::io::Errno) -> Self {
        use rustix::io::Errno as E;
        match e {
            E::NOENT => Self::Missing,
            E::EXIST => Self::Conflict,
            E::XDEV | E::LOOP | E::ACCESS | E::PERM => Self::Denied,
            E::NOSYS | E::OPNOTSUPP => Self::Unsupported,
            E::NOSPC | E::DQUOT => Self::Capacity,
            _ => Self::Io,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Service {
        service: String,
        action: String,
    },
    Initialize {},
    Inspect {},
    List {
        path: String,
    },
    Read {
        path: String,
    },
    Create {
        path: String,
        text: String,
    },
    Replace {
        path: String,
        expected_sha256: String,
        text: String,
    },
    Mkdir {
        path: String,
    },
    Move {
        path: String,
        destination: String,
        expected_sha256: String,
    },
    Trash {
        path: String,
        expected_sha256: String,
    },
    Find {
        name_contains: String,
    },
    Restore {
        recovery: String,
        destination: String,
        expected_sha256: String,
    },
}
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LocalToolRequest(<private parameters>)")
    }
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub kind: &'static str,
    pub bytes: u64,
}
#[derive(Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Output {
    Service {
        state: services::State,
        action: String,
    },
    Initialized,
    Inspection {
        workspace_available_bytes: u64,
        workspace_total_bytes: u64,
        memory_available_kib: u64,
        memory_total_kib: u64,
        cpu_ticks: Vec<u64>,
    },
    Listing {
        entries: Vec<Entry>,
        truncated: bool,
    },
    Text {
        text: String,
        sha256: String,
    },
    Changed {
        sha256: Option<String>,
        recovery: Option<String>,
    },
}
impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LocalToolOutput(<private result>)")
    }
}
pub struct Budget {
    cancel: Arc<AtomicBool>,
    deadline: Instant,
}
impl Budget {
    pub fn new(cancel: Arc<AtomicBool>, duration: Duration) -> Result<Self> {
        if duration.is_zero() || duration > Duration::from_secs(5) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            cancel,
            deadline: Instant::now() + duration,
        })
    }
    pub fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::SeqCst) {
            Err(Error::Cancelled)
        } else if Instant::now() >= self.deadline {
            Err(Error::Deadline)
        } else {
            Ok(())
        }
    }
}
pub fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
