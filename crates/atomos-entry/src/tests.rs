use super::*;
use std::{
    net::{Ipv4Addr, Ipv6Addr},
    process::Command,
};
use tokio_rustls::{rustls::ClientConfig, TlsConnector};

const HOST: &str = "entry.example.invalid";
const REQUEST: &[u8] = b"GET /ready HTTP/1.1\r\nHost: entry.example.invalid\r\n\r\n";

fn fixture() -> Settings {
    // Read the ephemeral key from a pipe without creating a key file.
    let generated = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=entry.example.invalid",
            "-addext",
            "subjectAltName=DNS:entry.example.invalid,DNS:alias.example.invalid",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
            "-addext",
            "extendedKeyUsage=serverAuth",
            "-keyout",
            "-",
            "-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(generated.status.success());
    let cert = rustls_pemfile::certs(&mut generated.stdout.as_slice())
        .next()
        .unwrap()
        .unwrap();
    let key = rustls_pemfile::private_key(&mut generated.stdout.as_slice())
        .unwrap()
        .unwrap();
    Settings {
        origin: format!("https://{HOST}"),
        address: (Ipv4Addr::new(10, 0, 0, 7), 443).into(),
        prefix: 24,
        chain: vec![cert.clone()],
        key,
        anchor: cert,
    }
}

#[test]
fn disabled_opens_nothing() {
    assert!(Entry::bind(None).unwrap().is_none());
    assert!(Entry::bind_with(None, |_| panic!("unexpected socket"))
        .unwrap()
        .is_none());
}

#[test]
fn canonical_origin_only() {
    assert_eq!(hostname("https://entry.example.invalid:443"), Ok(HOST));
    for bad in [
        "http://site.invalid",
        "https://site.invalid:444",
        "https://site.invalid/",
        "https://a@site.invalid",
        "https://site.invalid?x",
        "https://*.invalid",
        "https://site.invalid.",
        "https://127.0.0.1",
        "https://[::]",
        "https://Site.invalid",
        "https://a..invalid",
        "https://site.invalid#end",
    ] {
        assert_eq!(hostname(bad), Err(Error::Origin));
    }
}

#[test]
fn single_private_subnet_only() {
    let addr = |n| IpAddr::V4(Ipv4Addr::new(10, 0, 1, n));
    let v4 = Lan::new((addr(1), 443).into(), 24).unwrap();
    assert!(v4.allows(addr(2)));
    for denied in [
        addr(0),
        addr(255),
        Ipv4Addr::new(10, 0, 2, 1).into(),
        Ipv4Addr::LOCALHOST.into(),
        Ipv4Addr::new(10, 0, 1, 2).to_ipv6_mapped().into(),
    ] {
        assert!(!v4.allows(denied));
    }
    let v6 = Lan::new("[fd00::1]:443".parse().unwrap(), 64).unwrap();
    assert!(v6.allows("fd00::2".parse().unwrap()));
    assert!(!v6.allows("fd00:0:0:1::1".parse().unwrap()));
    assert!(!v6.allows(addr(1)));
    for (ip, prefix) in [
        (addr(0), 24),
        (addr(255), 24),
        (addr(1), 0),
        (addr(1), 33),
        (Ipv4Addr::UNSPECIFIED.into(), 24),
        (Ipv4Addr::LOCALHOST.into(), 24),
        (Ipv6Addr::UNSPECIFIED.into(), 64),
        ("2001:db8::1".parse().unwrap(), 64),
        ("fd00::1".parse().unwrap(), 47),
        ("fd00::1".parse().unwrap(), 129),
        (Ipv4Addr::new(192, 0, 2, 1).into(), 24),
        (Ipv4Addr::new(172, 16, 0, 1).into(), 11),
        (Ipv4Addr::new(192, 168, 0, 1).into(), 15),
    ] {
        assert!(matches!(
            Lan::new((ip, 443).into(), prefix),
            Err(Error::Address)
        ));
    }
}

fn refused(settings: Settings, expected: Error) {
    assert_eq!(
        Entry::bind_with(Some(settings), |_| panic!("bound before validation")).err(),
        Some(expected)
    );
}

#[test]
fn fail_before_listening() {
    let mut s = fixture();
    s.address.set_port(8443);
    refused(s, Error::Address);
    let mut s = fixture();
    s.origin = "https://wrong.example.invalid".into();
    refused(s, Error::Certificate);
    let mut s = fixture();
    s.key = fixture().key;
    refused(s, Error::Certificate);
    let mut s = fixture();
    s.anchor = fixture().anchor;
    refused(s, Error::Certificate);
    let mut s = fixture();
    s.chain.clear();
    refused(s, Error::Certificate);
    let id = Identity::new(fixture()).unwrap();
    for time in [
        Duration::ZERO,
        Duration::from_secs(UnixTime::now().as_secs() + 172800),
    ] {
        assert_eq!(
            id.verify(UnixTime::since_unix_epoch(time)),
            Err(Error::Certificate)
        );
    }
}

fn local() -> SocketAddr {
    (Ipv4Addr::LOCALHOST, 0).into()
}

#[tokio::test]
async fn missing_address_and_real_collision_have_no_fallback() {
    let unavailable = Entry::bind_with(Some(fixture()), |addr| {
        assert_eq!(addr.port(), 443);
        assert_eq!(addr.ip(), Ipv4Addr::new(10, 0, 0, 7));
        Err(io::ErrorKind::AddrNotAvailable.into())
    });
    assert_eq!(
        unavailable.err(),
        Some(Error::Socket(io::ErrorKind::AddrNotAvailable))
    );
    let occupied = listen(local()).unwrap();
    let addr = occupied.local_addr().unwrap();
    let conflict = Entry::bind_with(Some(fixture()), |_| listen(addr));
    assert_eq!(
        conflict.err(),
        Some(Error::Socket(io::ErrorKind::AddrInUse))
    );
    assert_eq!(occupied.local_addr().unwrap(), addr);
}

#[test]
fn no_other_http_surface() {
    assert!(readiness(REQUEST, HOST));
    assert!(!readiness(
        b"GET /ready HTTP/1.1\nHost: entry.example.invalid\r\n\r\n",
        HOST
    ));
    assert!(readiness(b"GET /ready HTTP/1.1\r\nHost: entry.example.invalid:443\r\nOrigin: https://entry.example.invalid\r\n\r\n",HOST));
    for bad in [
        "GET / HTTP/1.1",
        "POST /ready HTTP/1.1",
        "GET /ready?x HTTP/1.1",
        "GET /ready HTTP/1.0",
        "GET /ready HTTP/1.1\r\nHost: other.invalid",
        "GET /ready HTTP/1.1\r\nOrigin: https://other.invalid",
        "GET /ready HTTP/1.1\r\nContent-Length: 1",
        "GET /ready HTTP/1.1\r\nTransfer-Encoding: chunked",
    ] {
        assert!(!readiness(
            format!("{bad}\r\nHost: {HOST}\r\n\r\n").as_bytes(),
            HOST
        ));
    }
    assert!(!readiness(b"GET /ready HTTP/1.1\r\n\r\n", HOST));
    assert!(!readiness(&[REQUEST, REQUEST].concat(), HOST));
}

// Only this test module substitutes an ephemeral loopback socket. Production
// validation has no flag to accept a loopback address or nonstandard port.
fn isolated() -> (Entry, TlsConnector) {
    let s = fixture();
    let mut roots = RootCertStore::empty();
    roots.add(s.anchor.clone()).unwrap();
    let client =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
    let entry = Entry::bind_with(Some(s), |_| listen(local()))
        .unwrap()
        .unwrap();
    (entry, TlsConnector::from(Arc::new(client)))
}

#[tokio::test]
async fn off_network_peers_receive_no_tls_or_http() {
    for addr in [local(), (Ipv6Addr::LOCALHOST, 0).into()] {
        let mut s = fixture();
        if addr.is_ipv6() {
            s.address = "[fd00::1]:443".parse().unwrap();
            s.prefix = 64;
        }
        let mut entry = Entry::bind_with(Some(s), |_| listen(addr))
            .unwrap()
            .unwrap();
        let mut client = TcpStream::connect(entry.socket.local_addr().unwrap())
            .await
            .unwrap();
        assert_eq!(entry.serve_one().await, Err(Error::Denied));
        assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
    }
}

#[tokio::test]
async fn trusted_tls_returns_only_readiness() {
    let (mut entry, connector) = isolated();
    entry.lan.ip = Ipv4Addr::LOCALHOST.into();
    let address = entry.socket.local_addr().unwrap();
    let request = async {
        let client = TcpStream::connect(address).await.unwrap();
        let mut stream = connector
            .connect(HOST.try_into().unwrap(), client)
            .await
            .unwrap();
        stream.write_all(&REQUEST[..12]).await.unwrap();
        stream.write_all(&REQUEST[12..]).await.unwrap();
        let mut reply = vec![];
        stream.read_to_end(&mut reply).await.unwrap();
        assert_eq!(reply,b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 6\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nready\n");
    };
    let (result, ()) = tokio::join!(entry.serve_one(), request);
    result.unwrap();
    drop(entry);
    assert!(TcpStream::connect(address).await.is_err());
}

#[tokio::test]
async fn deny_wrong_host_and_excess_input_over_tls() {
    let (mut entry, connector) = isolated();
    entry.lan.ip = Ipv4Addr::LOCALHOST.into();
    let address = entry.socket.local_addr().unwrap();
    for bad in [
        b"GET /ready HTTP/1.1\r\nHost: wrong.invalid\r\n\r\n".as_slice(),
        &[b'x'; 4096],
    ] {
        let request = async {
            let client = TcpStream::connect(address).await.unwrap();
            let mut stream = connector
                .connect(HOST.try_into().unwrap(), client)
                .await
                .unwrap();
            stream.write_all(bad).await.unwrap();
            let mut reply = vec![];
            let _ = stream.read_to_end(&mut reply).await;
            assert!(reply.is_empty());
        };
        let (result, ()) = tokio::join!(entry.serve_one(), request);
        assert_eq!(result, Err(Error::Denied));
    }
}

#[tokio::test]
async fn plaintext_and_idle_clients_fail_closed() {
    let (mut entry, _) = isolated();
    entry.lan.ip = Ipv4Addr::LOCALHOST.into();
    let address = entry.socket.local_addr().unwrap();
    let mut client = TcpStream::connect(address).await.unwrap();
    client.write_all(REQUEST).await.unwrap();
    assert_eq!(entry.serve_one().await, Err(Error::Transport));
    let _idle = TcpStream::connect(address).await.unwrap();
    assert_eq!(entry.serve_one().await, Err(Error::Timeout));
}

#[tokio::test]
async fn another_valid_certificate_name_is_not_the_selected_origin() {
    let (mut entry, connector) = isolated();
    entry.lan.ip = Ipv4Addr::LOCALHOST.into();
    let address = entry.socket.local_addr().unwrap();
    let request = async {
        let client = TcpStream::connect(address).await.unwrap();
        let mut tls = connector
            .connect("alias.example.invalid".try_into().unwrap(), client)
            .await
            .unwrap();
        let mut reply = vec![];
        let _ = tls.read_to_end(&mut reply).await;
        assert!(reply.is_empty());
    };
    let (result, ()) = tokio::join!(entry.serve_one(), request);
    assert_eq!(result, Err(Error::Denied));
}

const LOGIN:&str="POST /login HTTP/1.1\r\nHost: entry.example.invalid\r\nOrigin: https://entry.example.invalid\r\nX-AtomOS-User: fixture\r\nX-AtomOS-Project: alpha\r\nContent-Type: application/octet-stream\r\nContent-Length: 13\r\n\r\nsample secret";

fn sessions() -> (Entry, TlsConnector) {
    let (mut e, client) = isolated();
    e.lan.ip = Ipv4Addr::LOCALHOST.into();
    e.enable_owner_sessions("fixture", "alpha").unwrap();
    e.sessions.as_mut().unwrap().synthetic = true;
    (e, client)
}

async fn exchange(
    e: &mut Entry,
    client: &TlsConnector,
    request: &str,
) -> (Result<(), Error>, String) {
    let addr = e.socket.local_addr().unwrap();
    let peer = async {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let mut tls = client.connect(HOST.try_into().unwrap(), tcp).await.unwrap();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        tls.write_all(format!("{head}\r\n\r\n").as_bytes())
            .await
            .unwrap();
        if !body.is_empty() {
            let _ = tls.write_all(body.as_bytes()).await;
        }
        let mut reply = String::new();
        let _ = tls.read_to_string(&mut reply).await;
        reply
    };
    tokio::join!(e.serve_one(), peer)
}

async fn ok(e: &mut Entry, client: &TlsConnector, request: &str) -> String {
    let (result, reply) = exchange(e, client, request).await;
    result.unwrap();
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(reply.contains("Cache-Control: no-store\r\n"));
    assert!(!reply.contains("sample secret"));
    reply
}

async fn forbidden(e: &mut Entry, client: &TlsConnector, request: &str) {
    let (result, reply) = exchange(e, client, request).await;
    result.unwrap();
    assert!(reply.starts_with("HTTP/1.1 403 Forbidden\r\n"));
    assert!(reply.ends_with("\r\n\r\n") && !reply.contains("Set-Cookie"));
}

async fn login(e: &mut Entry, c: &TlsConnector) -> (String, String) {
    let reply = ok(e, c, LOGIN).await;
    let (head, csrf) = reply.split_once("\r\n\r\n").unwrap();
    let cookie = head.split("Set-Cookie: __Host-atomos=").nth(1).unwrap();
    let key = cookie
        .strip_suffix("; Path=/; Secure; HttpOnly; SameSite=Strict")
        .unwrap();
    assert_eq!(key.len(), 64);
    assert_eq!(csrf.len(), 64);
    assert_ne!(key, csrf);
    (key.into(), csrf.into())
}

fn status(key: &str) -> String {
    format!("GET /session HTTP/1.1\r\nHost: {HOST}\r\nX-AtomOS-Project: alpha\r\nCookie: __Host-atomos={key}\r\n\r\n")
}

fn logout(key: &str, csrf: &str) -> String {
    format!("POST /logout HTTP/1.1\r\nHost: {HOST}\r\nOrigin: https://{HOST}\r\nX-AtomOS-Project: alpha\r\nX-AtomOS-CSRF: {csrf}\r\nCookie: __Host-atomos={key}\r\nContent-Length: 0\r\n\r\n")
}

#[tokio::test]
async fn sessions_require_explicit_configuration_and_survive_new_connections_only() {
    let (mut e, c) = sessions();
    let (key, csrf) = login(&mut e, &c).await;
    assert!(ok(&mut e, &c, &status(&key)).await.ends_with(&csrf));
    e.disable_owner_sessions();
    for request in [status(&key), LOGIN.into()] {
        assert_eq!(
            exchange(&mut e, &c, &request).await,
            (Err(Error::Denied), String::new())
        );
    }
    ok(&mut e, &c, std::str::from_utf8(REQUEST).unwrap()).await;
    let (mut restarted, client) = sessions();
    forbidden(&mut restarted, &client, &status(&key)).await;
    assert!(restarted.enable_owner_sessions("fixture", "").is_err());
    assert!(restarted.sessions.is_none());
}

#[tokio::test]
async fn session_rotation_logout_and_project_isolation() {
    let (mut e, c) = sessions();
    forbidden(&mut e, &c, &status("forged")).await;
    let (first, old) = login(&mut e, &c).await;
    let (key, csrf) = login(&mut e, &c).await;
    assert_ne!(key, first);
    assert_ne!(csrf, old);
    forbidden(&mut e, &c, &status(&first)).await;
    forbidden(&mut e, &c, &status(&key).replace("alpha", "beta")).await;
    forbidden(&mut e, &c, &logout(&key, &old)).await;
    forbidden(&mut e, &c, &logout(&key, &csrf).replace("alpha", "beta")).await;
    assert!(ok(&mut e, &c, &status(&key)).await.ends_with(&csrf));
    assert!(ok(&mut e, &c, &logout(&key, &csrf))
        .await
        .contains("SameSite=Strict; Max-Age=0"));
    forbidden(&mut e, &c, &status(&key)).await;
    forbidden(&mut e, &c, &logout(&key, &csrf)).await;
}

#[tokio::test]
async fn bad_credentials_and_throttling_never_create_a_session() {
    let (mut e, c) = sessions();
    forbidden(&mut e, &c, &LOGIN.replace("fixture", "other")).await;
    for _ in 0..4 {
        forbidden(&mut e, &c, &LOGIN.replace("sample", "failed")).await;
    }
    forbidden(&mut e, &c, LOGIN).await;
}

#[tokio::test]
async fn reject_ambiguous_or_cross_origin_requests_before_effects() {
    let (mut e, c) = sessions();
    let (key, csrf) = login(&mut e, &c).await;
    for bad in [
        LOGIN.replace("https://entry", "https://other"),
        LOGIN.replace("Origin:", "Other:"),
        LOGIN.replace("Content-Length: 13", "Content-Length: 513"),
        LOGIN.replace(
            "Content-Length: 13",
            "Content-Length: 13\r\nContent-Length: 13",
        ),
        LOGIN.replace("application/octet-stream", "text/plain"),
        LOGIN.replace(
            "X-AtomOS-User:",
            "Transfer-Encoding: chunked\r\nX-AtomOS-User:",
        ),
        logout(&key, &csrf).replace("Origin:", "Missing:"),
        logout(&key, &csrf).replace("https://entry", "https://foreign"),
        logout(&key, &csrf).replace("Cookie:", "X-AtomOS-CSRF: x\r\nCookie:"),
        status(&key).replace("Cookie:", "Cookie: unrelated=yes\r\nCookie:"),
        status(&key).replace(&key, &format!("{key}; __Host-atomos=x")),
    ] {
        assert_eq!(
            exchange(&mut e, &c, &bad).await,
            (Err(Error::Denied), String::new())
        );
    }
    assert!(ok(&mut e, &c, &status(&key)).await.ends_with(&csrf));
}

// Only the isolated process rehearsal starts this test binary. A fresh
// certificate and port are published to the caller's empty private directory.
#[tokio::test]
#[ignore = "bounded loopback peer for scripts/test-entry-isolation.py"]
async fn isolation_peer() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let mode = std::env::var("ATOMOS_TEST_ENTRY").unwrap();
    assert!(
        matches!(mode.as_str(), "sessions" | "ready")
            || cfg!(feature = "offline-chat") && mode == "chat"
    );
    assert_eq!(
        fs::metadata(".").unwrap().permissions().mode() & 0o777,
        0o700
    );
    let mut entry = Entry::bind_with(Some(fixture()), |_| listen(local()))
        .unwrap()
        .unwrap();
    entry.lan.ip = Ipv4Addr::LOCALHOST.into();
    if mode == "sessions" {
        entry.enable_owner_sessions("fixture", "alpha").unwrap();
        entry.sessions.as_mut().unwrap().synthetic = true;
    }
    #[cfg(feature = "offline-chat")]
    if mode == "chat" {
        let id = std::env::var("ATOMOS_TEST_ID").unwrap();
        let catalog = std::env::current_dir().unwrap().join("catalog");
        entry.enable_offline_chat("fixture", &catalog, &id).unwrap();
        #[cfg(feature = "browser-session")]
        if std::env::var("ATOMOS_TEST_CONTROL").as_deref() == Ok("enabled") {
            entry.enable_browser_chat("fixture", &catalog, &id).unwrap();
        }
        #[cfg(feature = "browser-session")]
        if std::env::var("ATOMOS_TEST_CONTROL").as_deref() == Ok("workspace") {
            entry.enable_browser_chat("fixture", &catalog, &id).unwrap();
            entry.enable_workspace().unwrap();
        }
        entry.sessions.as_mut().unwrap().synthetic = true;
    }
    let port = entry.socket.local_addr().unwrap().port();
    let pid = std::process::id();
    let mut info = format!("{pid} {port}\n").into_bytes();
    info.extend_from_slice(entry.identity.chain[0].as_ref());
    let mut file = fs::File::create_new(format!("peer-{pid}")).unwrap();
    std::io::Write::write_all(&mut file, &info).unwrap();
    drop(file);
    fs::rename(format!("peer-{pid}"), "peer").unwrap();

    timeout(Duration::from_secs(40), async {
        for _ in 0..48 {
            let _ = entry.serve_one().await;
        }
    })
    .await
    .ok();
}

#[tokio::test]
async fn owner_page_is_opt_in_and_separate_from_project_scope() {
    let (mut e, c) = sessions();
    let root = "GET / HTTP/1.1\r\nHost: entry.example.invalid\r\n\r\n";
    assert_eq!(exchange(&mut e, &c, root).await.0, Err(Error::Denied));
    e.enable_owner_page("fixture").unwrap();
    e.sessions.as_mut().unwrap().synthetic = true;
    for path in ["/", "/owner.js", "/owner.css", "/atomos.svg"] {
        let request = root.replace("GET / ", &format!("GET {path} "));
        let reply = ok(&mut e, &c, &request).await;
        let (headers, body) = reply.split_once("\r\n\r\n").unwrap();
        assert!(headers.contains("frame-ancestors 'none'"));
        assert!(headers.contains(&format!("Content-Length: {}", body.len())));
        assert!(!headers.contains("Set-Cookie") && !body.contains("fixture"));
    }
    for path in [
        "/?user=a",
        "/owner.js?token=a",
        "/../key.der",
        "/projects",
        "/provider",
    ] {
        assert_eq!(
            exchange(&mut e, &c, &root.replace("GET / ", &format!("GET {path} ")))
                .await
                .0,
            Err(Error::Denied)
        );
    }
    forbidden(&mut e, &c, LOGIN).await;
    let response = ok(&mut e, &c, &LOGIN.replace("alpha", "entry")).await;
    assert!(response.contains("Set-Cookie: __Host-atomos="));
    e.disable_owner_sessions();
    assert_eq!(exchange(&mut e, &c, root).await.0, Err(Error::Denied));
}

#[cfg(feature = "offline-chat")]
#[tokio::test]
async fn valid_owner_page_session_cannot_read_a_project() {
    let (mut e, c) = sessions();
    e.enable_owner_page("fixture").unwrap();
    e.sessions.as_mut().unwrap().synthetic = true;
    let page = ok(
        &mut e,
        &c,
        "GET / HTTP/1.1\r\nHost: entry.example.invalid\r\n\r\n",
    )
    .await;
    assert!(page.contains("owner access only") && !page.contains("id=\"timeline\""));
    let reply = ok(&mut e, &c, &LOGIN.replace("alpha", "entry")).await;
    let (head, csrf) = reply.split_once("\r\n\r\n").unwrap();
    let cookie = head
        .split("Set-Cookie: __Host-atomos=")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let request = logout(cookie, csrf)
        .replace("alpha", "entry")
        .replace("/logout", "/chat")
        .replace(
            "Content-Length: 0\r\n\r\n",
            "Content-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"kind\":\"page\"}",
        );
    forbidden(&mut e, &c, &request).await;
    for bad in [
        request.replace("Origin:", "Missing:"),
        request.replace("Content-Length: 15", "Content-Length: 4097"),
        request.replace("Cookie:", "X-AtomOS-CSRF: extra\r\nCookie:"),
    ] {
        assert_eq!(exchange(&mut e, &c, &bad).await.0, Err(Error::Denied));
    }
}
