//! Explicit operator invocation only. The working directory is a private, read-only credential directory.
#![forbid(unsafe_code)]
use atomos_entry::{Entry, Error, Settings};
use std::{env, fs, io::Read, os::unix::fs::MetadataExt, process::ExitCode};
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

fn credential(name: &str) -> Option<Vec<u8>> {
    let md = fs::symlink_metadata(name).ok()?;
    if !md.is_file()
        || md.nlink() != 1
        || md.mode() & 0o077 != 0
        || !(1..=16384).contains(&md.len())
    {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(name)
        .ok()?
        .take(16385)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 == md.len()).then_some(bytes)
}

async fn start() -> Option<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [flag, origin, address, prefix, owner, rest @ ..] = args.as_slice() else {
        return None;
    };
    if owner == "root" || owner == "0" {
        return None;
    }
    enum Mode<'a> {
        Login(&'a str),
        #[cfg(feature = "browser-session")]
        Browser(&'a str, &'a str, &'a str),
        #[cfg(feature = "offline-chat")]
        Chat(&'a str, &'a str, &'a str),
    }
    let mode = match (flag.as_str(), rest) {
        #[cfg(feature = "browser-session")]
        ("--browser-chat" | "--workspace", [catalog, project]) => {
            Mode::Browser(owner, catalog, project)
        }
        ("--owner-page", []) => Mode::Login(owner),
        #[cfg(feature = "offline-chat")]
        ("--offline-chat", [catalog, project]) => Mode::Chat(owner, catalog, project),
        _ => return None,
    };
    let settings = Settings {
        origin: origin.clone(),
        address: address.parse().ok()?,
        prefix: prefix.parse().ok()?,
        chain: vec![credential("leaf.der")?.into()],
        anchor: credential("anchor.der")?.into(),
        key: PrivateKeyDer::try_from(credential("key.der")?).ok()?,
    };
    let mut entry = Entry::bind(Some(settings)).ok()??;
    match mode {
        #[cfg(feature = "browser-session")]
        Mode::Browser(owner, catalog, project) => entry
            .enable_browser_chat(owner, std::path::Path::new(catalog), project)
            .ok()?,
        Mode::Login(owner) => entry.enable_owner_page(owner).ok()?,
        #[cfg(feature = "offline-chat")]
        Mode::Chat(owner, catalog, project) => entry
            .enable_offline_chat(owner, std::path::Path::new(catalog), project)
            .ok()?,
    }
    #[cfg(feature = "browser-session")]
    if flag == "--workspace" {
        entry.enable_workspace().ok()?;
    }
    loop {
        match entry.serve_one().await {
            Ok(()) | Err(Error::Denied | Error::Timeout | Error::Transport) => (),
            Err(_) => return None,
        }
    }
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return ExitCode::FAILURE;
    };
    let _ = rt.block_on(start());
    eprintln!("Owner entry unavailable");
    ExitCode::FAILURE
}
