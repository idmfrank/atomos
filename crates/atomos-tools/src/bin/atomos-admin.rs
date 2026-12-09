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
    let c = Config::load(Path::new(&a[2])).map_err(|e| {
        eprintln!("Broker startup: configuration rejected ({e:?}).");
        e
    })?;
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
    services::check_mounts().map_err(|e| {
        eprintln!("Broker startup: unsupported filesystem view.");
        e
    })?;
    if !rustix::thread::no_new_privs()? || rustix::process::getgid().as_raw() != c.gid {
        eprintln!("Broker startup: privilege or group gate rejected.");
        return Err(Error::Denied);
    }
    let caps = rustix::thread::capabilities(None)?;
    if !caps.effective.is_empty() || !caps.permitted.is_empty() || !caps.inheritable.is_empty() {
        eprintln!("Broker startup: nonempty capability set.");
        return Err(Error::Denied);
    }
    if rustix::net::socket(
        rustix::net::AddressFamily::INET,
        rustix::net::SocketType::STREAM,
        None,
    )
    .is_ok()
    {
        eprintln!("Broker startup: IPv4 socket creation was not denied.");
        return Err(Error::Denied);
    }
    let parent = c.socket.parent().ok_or(Error::Invalid)?;
    let m = fs::symlink_metadata(parent)?;
    if parent.canonicalize()? != parent
        || !m.is_dir()
        || m.uid() != 0
        || m.gid() != c.gid
        || m.mode() & 0o010 == 0
        || m.mode() & 0o022 != 0
        || c.socket.exists()
    {
        eprintln!("Broker startup: runtime path rejected.");
        return Err(Error::Denied);
    }
    // The installer assigns the socket group to the configured owner. No
    // credentials or group IDs are accepted from a task.
    let listener = UnixListener::bind(&c.socket).map_err(|e| {
        eprintln!("Broker startup: bind failed.");
        e
    })?;
    rustix::net::listen(&listener, 16)?;
    rustix::fs::chown(&c.socket, None, Some(rustix::process::Gid::from_raw(c.gid)))?;
    fs::set_permissions(&c.socket, fs::Permissions::from_mode(0o660))?;
    for incoming in listener.incoming() {
        let s = incoming?;
        if let Err(error) = services::serve_one(&c, s) {
            eprintln!("Broker request: transport refused ({error:?}).");
        }
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Service broker refused configuration or startup ({error:?}).");
        std::process::exit(1)
    }
}
