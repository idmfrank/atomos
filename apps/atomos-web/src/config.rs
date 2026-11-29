use serde::Deserialize;
use std::{
    fs,
    io::Read,
    net::{IpAddr, SocketAddr},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub bind: SocketAddr,
    pub host: String,
    pub allow: Vec<String>,
    pub owner: String,
    pub store: PathBuf,
    pub cert: PathBuf,
    pub key: PathBuf,
    #[serde(default)]
    pub delay: u64,
    #[serde(default)]
    pub tools: Option<atomos_tasks::local::Config>,
    #[serde(default)]
    pub store_bytes: Option<u64>,
}
fn uid() -> Result<u32, ()> {
    Ok(fs::metadata("/proc/self").map_err(|_| ())?.uid())
}
pub fn private_file(p: &Path, limit: u64) -> Result<Vec<u8>, ()> {
    let m = fs::symlink_metadata(p).map_err(|_| ())?;
    if !p.is_absolute()
        || p.canonicalize().map_err(|_| ())? != p
        || !m.is_file()
        || m.mode() & 0o077 != 0
        || m.nlink() != 1
        || m.uid() != uid()?
        || m.len() > limit
    {
        return Err(());
    }
    let mut bytes = Vec::new();
    fs::File::open(p)
        .map_err(|_| ())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() as u64 > limit {
        return Err(());
    }
    Ok(bytes)
}
pub fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback(),
        IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00 == 0xfc00),
    }
}
fn subnet(s: &str) -> Option<(IpAddr, u32)> {
    let (ip, bits) = s.split_once('/')?;
    let ip: IpAddr = ip.parse().ok()?;
    let bits: u32 = bits.parse().ok()?;
    let max = if ip.is_ipv4() { 32 } else { 128 };
    if bits == 0 || bits > max || !local(ip) {
        return None;
    }
    // Both ends must stay inside a single permitted private/loopback range.
    let last = match ip {
        IpAddr::V4(v) => {
            IpAddr::V4((u32::from(v) | (u32::MAX >> bits.min(31)) * u32::from(bits < 32)).into())
        }
        IpAddr::V6(v) => IpAddr::V6(
            (u128::from(v) | (u128::MAX >> bits.min(127)) * u128::from(bits < 128)).into(),
        ),
    };
    let first = match ip {
        IpAddr::V4(v) => IpAddr::V4((u32::from(v) & (u32::MAX << (32 - bits))).into()),
        IpAddr::V6(v) => IpAddr::V6((u128::from(v) & (u128::MAX << (128 - bits))).into()),
    };
    if !local(first) || !local(last) {
        return None;
    }
    Some((first, bits))
}
fn contains(network: (IpAddr, u32), peer: IpAddr) -> bool {
    match (network.0, peer) {
        (IpAddr::V4(n), IpAddr::V4(p)) => {
            u32::from(n) >> (32 - network.1) == u32::from(p) >> (32 - network.1)
        }
        (IpAddr::V6(n), IpAddr::V6(p)) => {
            u128::from(n) >> (128 - network.1) == u128::from(p) >> (128 - network.1)
        }
        _ => false,
    }
}
fn valid_host(host: &str, port: u16) -> bool {
    let Ok(authority) = host.parse::<hyper::http::uri::Authority>() else {
        return false;
    };
    // Browsers omit the default HTTPS port from both Host and Origin.
    authority.as_str() == host
        && authority.port_u16() == if port == 443 { None } else { Some(port) }
        && !host.bytes().any(|b| b.is_ascii_uppercase())
        && !host.contains('@')
}
impl Config {
    pub fn load() -> Result<Self, ()> {
        let mut args: Vec<_> = std::env::args_os().skip(1).collect();
        if args
            .first()
            .is_some_and(|v| v == "--initialize-local-store")
        {
            args.remove(0);
        }
        if args.len() != 2 || args[0] != "--config" {
            return Err(());
        }
        let c: Self =
            serde_json::from_slice(&private_file(Path::new(&args[1]), 16384)?).map_err(|_| ())?;
        c.local_paths(Path::new(&args[1]))?;
        c.validate()?;
        Ok(c)
    }
    fn local_paths(&self, config_path: &Path) -> Result<(), ()> {
        let Some(tools) = &self.tools else {
            return Ok(());
        };
        let root = &tools.workspace;
        let executable = std::env::current_exe().map_err(|_| ())?;
        if !root.is_absolute()
            || root
                .components()
                .any(|p| matches!(p, std::path::Component::ParentDir))
        {
            return Err(());
        }
        for path in [
            config_path,
            self.store.as_path(),
            self.cert.as_path(),
            self.key.as_path(),
            tools.binary.as_path(),
            executable.as_path(),
        ] {
            if !path.is_absolute()
                || path
                    .components()
                    .any(|p| matches!(p, std::path::Component::ParentDir))
                || path.starts_with(root)
                || root.starts_with(path)
            {
                return Err(());
            }
        }
        if let Some(service)=&tools.services {
            if service.socket.starts_with(root) || root.starts_with(&service.socket) {return Err(())}
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), ()> {
        if uid()? == 0
            || !local(self.bind.ip())
            || self.bind.port() == 0
            || self.delay > 30000
            || self.allow.is_empty()
            || self.allow.len() > 16
            || self.allow.iter().any(|s| subnet(s).is_none())
            || !self.allows(self.bind.ip())
            || self.host.len() > 253
            || self.host.is_empty()
        {
            return Err(());
        }
        if !valid_host(&self.host, self.bind.port())
            || self.owner.is_empty()
            || self.owner.len() > 32
            || !self
                .owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return Err(());
        }
        let passwd = fs::read_to_string("/etc/passwd").map_err(|_| ())?;
        if !passwd.lines().any(|l| {
            let p: Vec<_> = l.split(':').collect();
            p.len() == 7 && p[0] == self.owner && p[2].parse::<u32>().ok() == uid().ok()
        }) {
            return Err(());
        }
        // Dedicated policy must be installed deliberately; no fallback to PAM "other".
        let p = Path::new("/etc/pam.d/atomos-web");
        let m = fs::symlink_metadata(p).map_err(|_| ())?;
        if !m.is_file() || m.uid() != 0 || m.mode() & 0o022 != 0 {
            return Err(());
        }
        Ok(())
    }
    pub fn allows(&self, ip: IpAddr) -> bool {
        local(ip)
            && self
                .allow
                .iter()
                .filter_map(|s| subnet(s))
                .any(|n| contains(n, ip))
    }
    pub fn origin(&self) -> String {
        format!("https://{}", self.host)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_workspace_excludes_web_configuration_keys_store_and_executables() {
        let config_path = Path::new("/fixture/control/config.json");
        let mut c = Config {
            bind: "127.0.0.1:8443".parse().unwrap(),
            host: "localhost:8443".into(),
            allow: vec!["127.0.0.1/32".into()],
            owner: "fixture".into(),
            store: "/fixture/control/tasks".into(),
            cert: "/fixture/control/cert".into(),
            key: "/fixture/control/key".into(),
            delay: 0,
            store_bytes: Some(1048576),
            tools: Some(atomos_tasks::local::Config {
                workspace: "/fixture/workspace".into(),
                binary: "/fixture/control/tools".into(),
                max_bytes: 1048576,
                max_entries: 256,
                reserve_bytes: 65536,
                services: None,
            }),
        };
        assert!(c.local_paths(config_path).is_ok());
        for protected in [
            config_path.to_path_buf(),
            c.store.clone(),
            c.cert.clone(),
            c.key.clone(),
            c.tools.as_ref().unwrap().binary.clone(),
            std::env::current_exe().unwrap(),
        ] {
            c.tools.as_mut().unwrap().workspace = protected.parent().unwrap().to_path_buf();
            assert!(c.local_paths(config_path).is_err());
        }
        c.tools.as_mut().unwrap().workspace = "/fixture/workspace".into();
        c.store = "/fixture/workspace2/tasks".into();
        assert!(
            c.local_paths(config_path).is_ok(),
            "sibling names are not ancestors"
        );
        c.store = "/fixture/workspace/tasks".into();
        assert!(c.local_paths(config_path).is_err());
    }
    #[test]
    fn network_boundaries() {
        assert!(valid_host("local.example", 443));
        assert!(!valid_host("local.example:443", 443));
        assert!(valid_host("local.example:8443", 8443));
        assert!(!valid_host("local.example", 8443));
        assert!(!valid_host("owner@local.example:8443", 8443));
        let c = Config {
            bind: "127.0.0.1:8443".parse().unwrap(),
            host: "localhost:8443".into(),
            allow: vec!["127.0.0.1/32".into(), "fd00::/8".into()],
            owner: "fixture".into(),
            store: "/fixture".into(),
            cert: "/fixture".into(),
            key: "/fixture".into(),
            delay: 0,
            tools: None,
            store_bytes: None,
        };
        assert!(c.allows("127.0.0.1".parse().unwrap()));
        assert!(!c.allows("127.0.0.2".parse().unwrap()));
        assert!(c.allows("fd12::1".parse().unwrap()));
        assert!(!c.allows("fe80::1".parse().unwrap()));
        assert!(!c.allows("::ffff:127.0.0.1".parse().unwrap()));
        for n in [
            "0.0.0.0/0",
            "::/0",
            "127.0.0.1/1",
            "fc00::/6",
            "8.8.8.8/32",
            "::ffff:127.0.0.1/128",
        ] {
            assert!(subnet(n).is_none(), "{n}");
        }
    }
}
