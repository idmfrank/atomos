#![forbid(unsafe_code)]
use atomos_tools::{
    services::{self, Config},
    Error, Result,
};
use std::{
    fs,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::UnixListener,
    },
    path::Path,
};
fn run() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() != 3 || a[1] != "--config" {
        return Err(Error::Invalid);
    }
    let c = Config::load(Path::new(&a[2]))?;
    if a[0] == "--policy" {
        println!("{}", c.binding()?);
        return Ok(());
    }
    if let Some(n) = a[0].strip_prefix("--render=") {
        let s = c
            .services
            .iter()
            .find(|s| s.name == n)
            .ok_or(Error::Denied)?;
        print!("{}", Config::render(s));
        return Ok(());
    }
    if a[0] != "--serve" {
        return Err(Error::Invalid);
    }
    if !rustix::thread::no_new_privs()? || rustix::process::getgid().as_raw() != c.gid {
        return Err(Error::Denied);
    }
    let caps = rustix::thread::capabilities(None)?;
    if !caps.effective.is_empty() || !caps.permitted.is_empty() || !caps.inheritable.is_empty() {
        return Err(Error::Denied);
    }
    if rustix::net::socket(
        rustix::net::AddressFamily::INET,
        rustix::net::SocketType::STREAM,
        None,
    )
    .is_ok()
    {
        return Err(Error::Denied);
    }
    let parent = c.socket.parent().ok_or(Error::Invalid)?;
    let m = fs::symlink_metadata(parent)?;
    if parent.canonicalize()? != parent
        || !m.is_dir()
        || m.uid() != 0
        || m.mode() & 0o022 != 0
        || c.socket.exists()
    {
        return Err(Error::Denied);
    }
    // The installer assigns the socket group to the configured owner. No
    // credentials or group IDs are accepted from a task.
    let listener = UnixListener::bind(&c.socket)?;
    rustix::net::listen(&listener, 16)?;
    rustix::fs::chown(&c.socket, None, Some(rustix::process::Gid::from_raw(c.gid)))?;
    fs::set_permissions(&c.socket, fs::Permissions::from_mode(0o660))?;
    for incoming in listener.incoming() {
        let s = incoming?;
        let _ = services::serve_one(&c, s);
    }
    Ok(())
}
fn main() {
    if run().is_err() {
        eprintln!("Service broker refused configuration or startup.");
        std::process::exit(1)
    }
}
