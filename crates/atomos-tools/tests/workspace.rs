use atomos_tools::{digest, Budget, Error, Limits, Output, Request, Workspace};
use std::{
    fs,
    os::fd::AsRawFd,
    os::unix::fs::{symlink, PermissionsExt},
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
struct Fixture {
    base: PathBuf,
    root: PathBuf,
    limits: Limits,
}
impl Fixture {
    fn empty() -> Self {
        let base = std::env::temp_dir().join(format!(
            "atomos-tools-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
        let root = base.join("workspace");
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        Self {
            base,
            root,
            limits: Limits {
                bytes: 1048576,
                entries: 256,
                reserve_bytes: 65536,
            },
        }
    }
    fn new() -> Self {
        let f = Self::empty();
        f.run(Request::Initialize {}).unwrap();
        f
    }
    fn run(&self, request: Request) -> Result<Output, Error> {
        Workspace::open(&self.root, self.limits)?.execute(
            request,
            &Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4))?,
        )
    }
    fn seed(&self, path: &str, data: &[u8]) {
        let p = self.root.join(path);
        fs::write(&p, data).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o600)).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}
fn receipt(out: Output) -> String {
    match out {
        Output::Changed {
            recovery: Some(r), ..
        } => r,
        _ => panic!("missing recovery artifact"),
    }
}
#[test]
fn registration_requires_empty_private_workspace_and_rejects_reset() {
    let f = Fixture::empty();
    f.seed("existing.txt", b"preserve");
    assert_eq!(f.run(Request::Initialize {}).unwrap_err(), Error::Conflict);
    assert_eq!(fs::read(f.root.join("existing.txt")).unwrap(), b"preserve");
    fs::remove_file(f.root.join("existing.txt")).unwrap();
    f.run(Request::Initialize {}).unwrap();
    assert_eq!(f.run(Request::Initialize {}).unwrap_err(), Error::Conflict);
    fs::set_permissions(&f.root, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        Workspace::open(&f.root, f.limits),
        Err(Error::Denied)
    ));
}
#[test]
fn missing_corrupted_or_linked_policy_never_initializes_implicitly() {
    let f = Fixture::empty();
    assert!(f.run(Request::Read { path: "a".into() }).is_err());
    assert!(!f.root.join(".atomos").exists());
    f.run(Request::Initialize {}).unwrap();
    f.seed(".atomos/policy", b"other-policy");
    assert_eq!(
        f.run(Request::Mkdir { path: "new".into() }).unwrap_err(),
        Error::Denied
    );
    assert!(!f.root.join("new").exists());
}
#[test]
fn create_replace_restore_move_and_trash_have_independent_verified_effects() {
    let f = Fixture::new();
    f.run(Request::Create {
        path: "notes.txt".into(),
        text: "pending\nkeep".into(),
    })
    .unwrap();
    assert_eq!(
        fs::read(f.root.join("notes.txt")).unwrap(),
        b"pending\nkeep"
    );
    let recovery = receipt(
        f.run(Request::Replace {
            path: "notes.txt".into(),
            expected_sha256: digest(b"pending\nkeep"),
            text: "verified\nkeep".into(),
        })
        .unwrap(),
    );
    assert_eq!(
        fs::read(f.root.join("notes.txt")).unwrap(),
        b"verified\nkeep"
    );
    assert_eq!(
        fs::read(f.root.join(".atomos").join(&recovery)).unwrap(),
        b"pending\nkeep"
    );
    f.run(Request::Restore {
        recovery,
        destination: "original.txt".into(),
        expected_sha256: digest(b"pending\nkeep"),
    })
    .unwrap();
    assert_eq!(
        fs::read(f.root.join("original.txt")).unwrap(),
        b"pending\nkeep"
    );
    f.run(Request::Mkdir {
        path: "logs".into(),
    })
    .unwrap();
    f.run(Request::Move {
        path: "notes.txt".into(),
        destination: "logs/notes.txt".into(),
        expected_sha256: digest(b"verified\nkeep"),
    })
    .unwrap();
    assert!(!f.root.join("notes.txt").exists());
    assert_eq!(
        fs::read(f.root.join("logs/notes.txt")).unwrap(),
        b"verified\nkeep"
    );
    let recovery = receipt(
        f.run(Request::Trash {
            path: "logs/notes.txt".into(),
            expected_sha256: digest(b"verified\nkeep"),
        })
        .unwrap(),
    );
    assert!(!f.root.join("logs/notes.txt").exists());
    assert_eq!(
        fs::read(f.root.join(".atomos").join(&recovery)).unwrap(),
        b"verified\nkeep"
    );
    f.run(Request::Restore {
        recovery,
        destination: "restored.txt".into(),
        expected_sha256: digest(b"verified\nkeep"),
    })
    .unwrap();
    assert_eq!(
        fs::read(f.root.join("restored.txt")).unwrap(),
        b"verified\nkeep"
    );
    assert_eq!(
        fs::metadata(f.root.join("restored.txt"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(f.root.join("logs"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}
#[test]
fn stale_hash_and_existing_destinations_reject_before_mutation() {
    let f = Fixture::new();
    f.seed("one", b"original");
    f.seed("two", b"untouched");
    let initial = fs::read_dir(f.root.join(".atomos")).unwrap().count();
    assert_eq!(
        f.run(Request::Replace {
            path: "one".into(),
            expected_sha256: digest(b"stale"),
            text: "bad".into()
        })
        .unwrap_err(),
        Error::Conflict
    );
    assert_eq!(
        f.run(Request::Create {
            path: "one".into(),
            text: "bad".into()
        })
        .unwrap_err(),
        Error::Conflict
    );
    assert_eq!(
        f.run(Request::Move {
            path: "one".into(),
            destination: "two".into(),
            expected_sha256: digest(b"original")
        })
        .unwrap_err(),
        Error::Conflict
    );
    assert_eq!(fs::read(f.root.join("one")).unwrap(), b"original");
    assert_eq!(fs::read(f.root.join("two")).unwrap(), b"untouched");
    assert_eq!(
        fs::read_dir(f.root.join(".atomos")).unwrap().count(),
        initial
    );
}
#[test]
fn unsafe_paths_and_reserved_state_are_rejected_without_outside_changes() {
    let f = Fixture::new();
    let sentinel = f.base.join("sentinel");
    fs::write(&sentinel, b"outside").unwrap();
    for path in [
        "../sentinel",
        "/etc/passwd",
        "https://outside.invalid/file",
        "a/../../b",
        "a//b",
        "a/",
        "a\\b",
        ".atomos/policy",
        "a/.atomos-key",
        "a/./b",
    ] {
        assert!(
            f.run(Request::Create {
                path: path.into(),
                text: "bad".into()
            })
            .is_err(),
            "{path}"
        );
    }
    assert_eq!(fs::read(sentinel).unwrap(), b"outside");
    assert_eq!(fs::read_dir(&f.root).unwrap().count(), 1);
}
#[test]
fn symlinks_hardlinks_and_special_files_are_never_read() {
    let f = Fixture::new();
    let outside = f.base.join("outside");
    fs::write(&outside, b"private").unwrap();
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o600)).unwrap();
    symlink(&outside, f.root.join("link")).unwrap();
    assert_eq!(
        f.run(Request::Read {
            path: "link".into()
        })
        .unwrap_err(),
        Error::Denied
    );
    fs::hard_link(&outside, f.root.join("hard")).unwrap();
    assert_eq!(
        f.run(Request::Read {
            path: "hard".into()
        })
        .unwrap_err(),
        Error::Denied
    );
    assert!(std::process::Command::new("mkfifo")
        .arg(f.root.join("fifo"))
        .status()
        .unwrap()
        .success());
    fs::set_permissions(f.root.join("fifo"), fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        f.run(Request::Read {
            path: "fifo".into()
        })
        .unwrap_err(),
        Error::Denied
    );
    // Bind through the fixture directory FD so a long private TMPDIR does not
    // exceed sockaddr_un, while the socket still lives in this workspace.
    let directory = fs::File::open(&f.root).unwrap();
    let _listener = std::os::unix::net::UnixListener::bind(format!(
        "/proc/self/fd/{}/socket",
        directory.as_raw_fd()
    ))
    .unwrap();
    assert_eq!(
        f.run(Request::Read {
            path: "socket".into()
        })
        .unwrap_err(),
        Error::Denied
    );
    assert_eq!(fs::read(outside).unwrap(), b"private");
}
#[test]
fn quotas_include_recovery_artifacts_and_reject_oversized_files() {
    let mut f = Fixture::new();
    f.limits.bytes = 65536;
    for n in 0..7 {
        f.run(Request::Create {
            path: format!("f{n}"),
            text: "x".repeat(8192),
        })
        .unwrap();
    }
    assert_eq!(
        f.run(Request::Create {
            path: "overflow".into(),
            text: "x".repeat(8192)
        })
        .unwrap_err(),
        Error::Capacity
    );
    assert!(!f.root.join("overflow").exists());
    assert_eq!(
        f.run(Request::Replace {
            path: "f0".into(),
            expected_sha256: digest("x".repeat(8192).as_bytes()),
            text: "y".repeat(8192)
        })
        .unwrap_err(),
        Error::Capacity
    );
    assert_eq!(fs::read(f.root.join("f0")).unwrap(), vec![b'x'; 8192]);
    assert_eq!(
        f.run(Request::Create {
            path: "too-big".into(),
            text: "x".repeat(8193)
        })
        .unwrap_err(),
        Error::Capacity
    );
}
#[test]
fn entry_cap_and_search_results_are_explicitly_bounded() {
    let mut f = Fixture::new();
    f.limits.entries = 8;
    for n in 0..6 {
        f.run(Request::Create {
            path: format!("note{n}.txt"),
            text: "x".into(),
        })
        .unwrap();
    }
    assert_eq!(
        f.run(Request::Mkdir {
            path: "overflow".into()
        })
        .unwrap_err(),
        Error::Capacity
    );
    let out = f
        .run(Request::Find {
            name_contains: ".txt".into(),
        })
        .unwrap();
    match out {
        Output::Listing { entries, truncated } => {
            assert_eq!(entries.len(), 6);
            assert!(!truncated);
            assert!(entries.iter().all(|e| e.bytes == 1));
        }
        _ => panic!("listing"),
    }
}
#[test]
fn cancel_and_expired_budget_have_no_dispatch_or_staging_effect() {
    let f = Fixture::new();
    let before = fs::read_dir(f.root.join(".atomos")).unwrap().count();
    let cancel = Arc::new(AtomicBool::new(true));
    let w = Workspace::open(&f.root, f.limits).unwrap();
    let b = Budget::new(cancel, Duration::from_secs(1)).unwrap();
    assert_eq!(
        w.execute(
            Request::Create {
                path: "cancelled".into(),
                text: "x".into()
            },
            &b
        )
        .unwrap_err(),
        Error::Cancelled
    );
    let w = Workspace::open(&f.root, f.limits).unwrap();
    let b = Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_nanos(1)).unwrap();
    std::thread::sleep(Duration::from_millis(1));
    assert_eq!(
        w.execute(
            Request::Create {
                path: "expired".into(),
                text: "x".into()
            },
            &b
        )
        .unwrap_err(),
        Error::Deadline
    );
    assert!(!f.root.join("cancelled").exists());
    assert!(!f.root.join("expired").exists());
    assert_eq!(
        fs::read_dir(f.root.join(".atomos")).unwrap().count(),
        before
    );
}
#[test]
fn redacted_debug_and_strict_request_shapes_do_not_grant_authority() {
    let r: Request =
        serde_json::from_str(r#"{"op":"create","path":"private-label","text":"private-content"}"#)
            .unwrap();
    let s = format!("{r:?}");
    assert!(!s.contains("private-label") && !s.contains("private-content"));
    for raw in [
        r#"{"op":"shell","command":"true"}"#,
        r#"{"op":"inspect","approved":true}"#,
        r#"{"op":"initialize","op":"inspect"}"#,
    ] {
        assert!(serde_json::from_str::<Request>(raw).is_err());
    }
    assert!(Limits {
        bytes: 1,
        entries: 256,
        reserve_bytes: 65536
    }
    .validate()
    .is_err());
    assert!(Limits {
        bytes: 65536,
        entries: 513,
        reserve_bytes: 65536
    }
    .validate()
    .is_err());
    assert!(Limits {
        bytes: 65536,
        entries: 8,
        reserve_bytes: 0
    }
    .validate()
    .is_err());
}
#[test]
fn file_reads_are_utf8_and_listing_truncation_is_visible() {
    let mut f = Fixture::new();
    f.seed("binary", &[255]);
    assert_eq!(
        f.run(Request::Read {
            path: "binary".into()
        })
        .unwrap_err(),
        Error::Invalid
    );
    for n in 0..140 {
        f.seed(&format!("file{n:03}"), b"x");
    }
    f.limits.entries = 256;
    match f.run(Request::List { path: ".".into() }).unwrap() {
        Output::Listing { entries, truncated } => {
            assert_eq!(entries.len(), 128);
            assert!(truncated);
            assert!(entries.iter().all(|e| !e.path.starts_with(".atomos")));
        }
        _ => panic!("listing"),
    }
}
#[test]
fn competing_workspace_owners_cannot_both_hold_the_lease() {
    let f = Fixture::new();
    let first = Workspace::open(&f.root, f.limits).unwrap();
    assert!(matches!(
        Workspace::open(&f.root, f.limits),
        Err(Error::Conflict)
    ));
    drop(first);
    assert!(Workspace::open(&f.root, f.limits).is_ok());
}
