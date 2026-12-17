//! Private HTTPS readiness only. No launcher, configuration discovery or worker access.
#![forbid(unsafe_code)]

use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpSocket, TcpStream},
    time::timeout,
};
use tokio_rustls::{
    rustls::{
        self,
        client::{danger::ServerCertVerifier, WebPkiServerVerifier},
        pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
        RootCertStore, ServerConfig,
    },
    TlsAcceptor,
};

const DEADLINE: Duration = Duration::from_secs(5);
const READY: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 6\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nready\n";

/// Only an explicit configuration can activate the entry. The trust anchor
/// must come from a separately trusted operator source.
pub struct Settings {
    pub origin: String,
    pub address: SocketAddr,
    /// Prefix length of the single client subnet containing the bind address.
    pub prefix: u8,
    pub chain: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
    pub anchor: CertificateDer<'static>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Origin,
    Address,
    Certificate,
    Socket(io::ErrorKind),
    Denied,
    Timeout,
    Transport,
}

struct Lan {
    ip: IpAddr,
    prefix: u8,
}

impl Lan {
    fn new(address: SocketAddr, prefix: u8) -> Result<Self, Error> {
        if address.port() != 443 {
            return Err(Error::Address);
        }
        let ip = address.ip();
        match address {
            SocketAddr::V4(a) => {
                let minimum = match a.ip().octets() {
                    [10, ..] => 8,
                    [172, 16..=31, ..] => 12,
                    [192, 168, ..] => 16,
                    _ => return Err(Error::Address),
                };
                if !(minimum..=30).contains(&prefix) {
                    return Err(Error::Address);
                }
            }
            SocketAddr::V6(a) => {
                if !a.ip().is_unique_local()
                    || !(48..=128).contains(&prefix)
                    || a.scope_id() != 0
                    || a.flowinfo() != 0
                {
                    return Err(Error::Address);
                }
            }
        }
        let lan = Self { ip, prefix };
        if !lan.allows(ip) {
            return Err(Error::Address);
        }
        Ok(lan)
    }

    fn allows(&self, peer: IpAddr) -> bool {
        match (self.ip, peer) {
            (IpAddr::V4(local), IpAddr::V4(remote)) => {
                let mask = u32::MAX << (32 - self.prefix);
                let host = remote.to_bits() & !mask;
                (local.to_bits() & mask) == (remote.to_bits() & mask) && host != 0 && host != !mask
            }
            (IpAddr::V6(local), IpAddr::V6(remote)) => {
                let mask = u128::MAX << (128 - self.prefix);
                (local.to_bits() & mask) == (remote.to_bits() & mask)
            }
            _ => false,
        }
    }
}

fn hostname(origin: &str) -> Result<&str, Error> {
    let authority = origin.strip_prefix("https://").ok_or(Error::Origin)?;
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    if host.len() > 253
        || !host.contains('.')
        || host.parse::<IpAddr>().is_ok()
        || !host
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .bytes()
            .any(|b| b.is_ascii_lowercase())
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return Err(Error::Origin);
    }
    Ok(host)
}

struct Identity {
    host: String,
    chain: Vec<CertificateDer<'static>>,
    verifier: Arc<WebPkiServerVerifier>,
    acceptor: TlsAcceptor,
}

impl Identity {
    fn new(settings: Settings) -> Result<Self, Error> {
        let host = hostname(&settings.origin)?.to_owned();
        let mut roots = RootCertStore::empty();
        roots.add(settings.anchor).map_err(|_| Error::Certificate)?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                .build()
                .map_err(|_| Error::Certificate)?;
        let mut tls = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| Error::Certificate)?
            .with_no_client_auth()
            .with_single_cert(settings.chain.clone(), settings.key)
            .map_err(|_| Error::Certificate)?;
        tls.send_tls13_tickets = 0;
        tls.alpn_protocols = vec![b"http/1.1".to_vec()];
        let identity = Self {
            host,
            chain: settings.chain,
            verifier,
            acceptor: TlsAcceptor::from(Arc::new(tls)),
        };
        identity.verify(UnixTime::now())?;
        Ok(identity)
    }

    fn verify(&self, now: UnixTime) -> Result<(), Error> {
        let (leaf, chain) = self.chain.split_first().ok_or(Error::Certificate)?;
        let name = ServerName::try_from(self.host.as_str()).map_err(|_| Error::Origin)?;
        self.verifier
            .verify_server_cert(leaf, chain, &name, &[], now)
            .map(|_| ())
            .map_err(|_| Error::Certificate)
    }
}

pub struct Entry {
    socket: TcpListener,
    lan: Lan,
    identity: Identity,
}

fn listen(address: SocketAddr) -> io::Result<TcpListener> {
    let socket = if address.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    socket.bind(address)?;
    socket.listen(8)
}

impl Entry {
    /// Call within a Tokio runtime with I/O and time enabled. None opens no socket.
    pub fn bind(settings: Option<Settings>) -> Result<Option<Self>, Error> {
        Self::bind_with(settings, listen)
    }

    fn bind_with(
        settings: Option<Settings>,
        open: impl FnOnce(SocketAddr) -> io::Result<TcpListener>,
    ) -> Result<Option<Self>, Error> {
        let Some(settings) = settings else {
            return Ok(None);
        };
        let address = settings.address;
        let lan = Lan::new(address, settings.prefix)?;
        let identity = Identity::new(settings)?;
        let socket = open(address).map_err(|e| Error::Socket(e.kind()))?;
        Ok(Some(Self {
            socket,
            lan,
            identity,
        }))
    }

    /// Wait for one peer. No spawned tasks, retries, redirects or worker health claims.
    pub async fn serve_one(&mut self) -> Result<(), Error> {
        let (client, peer) = self
            .socket
            .accept()
            .await
            .map_err(|e| Error::Socket(e.kind()))?;
        if !self.lan.allows(peer.ip()) {
            return Err(Error::Denied);
        }
        timeout(DEADLINE, self.respond(client))
            .await
            .map_err(|_| Error::Timeout)?
    }

    async fn respond(&self, client: TcpStream) -> Result<(), Error> {
        self.identity.verify(UnixTime::now())?;
        let mut tls = self
            .identity
            .acceptor
            .accept(client)
            .await
            .map_err(|_| Error::Transport)?;
        let host = self.identity.host.as_str();
        if tls.get_ref().1.server_name() != Some(host) {
            return Err(Error::Denied);
        }
        let mut buf = [0u8; 4096];
        let mut used = 0;
        while used < buf.len() {
            let n = tls
                .read(&mut buf[used..])
                .await
                .map_err(|_| Error::Transport)?;
            if n == 0 {
                break;
            }
            used += n;
            if buf[used.saturating_sub(n + 3)..used]
                .windows(4)
                .any(|s| s == b"\r\n\r\n")
            {
                if !readiness(&buf[..used], host) {
                    return Err(Error::Denied);
                }
                tls.write_all(READY).await.map_err(|_| Error::Transport)?;
                return tls.shutdown().await.map_err(|_| Error::Transport);
            }
        }
        Err(Error::Denied)
    }
}

fn readiness(bytes: &[u8], host: &str) -> bool {
    if !bytes.starts_with(b"GET /ready HTTP/1.1\r\n")
        || bytes.windows(2).any(|w| w[1] == b'\n' && w[0] != b'\r')
    {
        return false;
    }
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut req = httparse::Request::new(&mut headers);
    if req.parse(bytes) != Ok(httparse::Status::Complete(bytes.len())) {
        return false;
    }
    let mut seen_host = false;
    let mut seen_origin = false;
    for h in req.headers.iter() {
        match h.name.to_ascii_lowercase().as_str() {
            "host" => {
                if seen_host
                    || !(h.value == host.as_bytes() || h.value == format!("{host}:443").as_bytes())
                {
                    return false;
                }
                seen_host = true;
            }
            "origin" => {
                if seen_origin
                    || std::str::from_utf8(h.value)
                        .ok()
                        .and_then(|v| hostname(v).ok())
                        != Some(host)
                {
                    return false;
                }
                seen_origin = true;
            }
            "content-length" | "transfer-encoding" | "expect" | "upgrade" => return false,
            _ => {}
        }
    }
    seen_host
}

#[cfg(test)]
mod tests;
