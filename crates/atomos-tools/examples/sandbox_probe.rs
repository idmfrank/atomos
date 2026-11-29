#![forbid(unsafe_code)]
//! Disposable-fixture kernel adversarial probe. Not a production tool or bypass.
use atomos_tools::{isolation, Limits, Workspace};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
fn main() {
    isolation::startup().unwrap();
    let a: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(a.len(), 3);
    let root = PathBuf::from(&a[0]);
    let outside = PathBuf::from(&a[1]);
    let mode = &a[2];
    let workspace = Workspace::open(
        &root,
        Limits {
            bytes: 1048576,
            entries: 256,
            reserve_bytes: 65536,
        },
    )
    .unwrap();
    let held = rustix::fs::openat(
        rustix::fs::CWD,
        root.join("subdir"),
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .unwrap();
    isolation::restrict(&workspace).unwrap();
    if mode == "reparent" {
        println!("READY");
        std::io::stdout().flush().unwrap();
        let mut go = [0; 1];
        std::io::stdin().read_exact(&mut go).unwrap();
        assert!(rustix::fs::openat(
            &held,
            "escape.txt",
            rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::CREATE | rustix::fs::OFlags::EXCL,
            rustix::fs::Mode::from_bits_truncate(0o600)
        )
        .is_err());
    } else {
        assert_eq!(
            std::fs::read(outside.join("sentinel")).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            std::fs::write(outside.join("escape.txt"), b"no")
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            std::net::UdpSocket::bind("127.0.0.1:0").unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            std::os::unix::net::UnixStream::pair().unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert!(std::process::Command::new("/usr/bin/true")
            .status()
            .is_err());
    }
    println!("PASS");
}
