use super::*;
use atomos_tasks::{worker::POLICY, Runtime};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Fixture {
    dir: PathBuf,
    cert: Vec<u8>,
    port: u16,
    run: tokio::task::JoinHandle<Result<(), ()>>,
}
impl Fixture {
    async fn new(allow: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "atomos-tls-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let cert = dir.join("cert.pem");
        let key = dir.join("key.pem");
        assert!(Command::new("openssl")
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-sha256",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=DNS:localhost",
                "-addext",
                "basicConstraints=critical,CA:FALSE"
            ])
            .arg("-keyout")
            .arg(&key)
            .arg("-out")
            .arg(&cert)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success());
        for p in [&cert, &key] {
            fs::set_permissions(p, fs::Permissions::from_mode(0o600)).unwrap();
        }
        let store = dir.join("store");
        drop(Runtime::initialize(&store, "fixture", POLICY, 1024 * 1024).unwrap());
        let reserve = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = reserve.local_addr().unwrap().port();
        drop(reserve);
        let c = Config {
            bind: format!("127.0.0.1:{port}").parse().unwrap(),
            host: format!("localhost:{port}"),
            allow: vec![allow.into()],
            owner: "fixture".into(),
            store,
            cert: cert.clone(),
            key,
            delay: 0,
            tools: None, store_bytes: None,
        };
        let run = tokio::spawn(run(c));
        for _ in 0..100 {
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_ok()
            {
                break;
            }
            assert!(!run.is_finished(), "fixture failed before readiness");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Self {
            dir,
            cert: fs::read(cert).unwrap(),
            port,
            run,
        }
    }
    async fn shutdown(mut self) {
        self.run.abort();
        let _ = (&mut self.run).await;
        fs::remove_dir_all(&self.dir).unwrap();
    }
    fn client(&self, trust: bool) -> tokio_rustls::TlsConnector {
        let mut roots = rustls::RootCertStore::empty();
        if trust {
            for cert in rustls_pemfile::certs(&mut &self.cert[..]) {
                roots.add(cert.unwrap()).unwrap();
            }
        }
        let config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        tokio_rustls::TlsConnector::from(Arc::new(config))
    }
    async fn request(&self, request: &str) -> String {
        let raw = tokio::net::TcpStream::connect(("127.0.0.1", self.port))
            .await
            .unwrap();
        let mut socket = self
            .client(true)
            .connect("localhost".try_into().unwrap(), raw)
            .await
            .unwrap();
        socket.write_all(request.as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        let _ = socket.read_to_end(&mut bytes).await;
        String::from_utf8(bytes).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.run.abort(); /* Tokio cancels after returning to the runtime. */
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn verified_tls_and_http_security_headers() {
    let f = Fixture::new("127.0.0.1/32").await;
    let r = f
        .request(&format!(
            "GET / HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
            f.port
        ))
        .await;
    assert!(r.starts_with("HTTP/1.1 200"));
    assert!(r.contains("Synthetic execution mode"));
    assert!(r.contains("content-security-policy:"));
    let r = f
        .request("GET / HTTP/1.1\r\nHost: attacker.invalid\r\n\r\n")
        .await;
    assert!(r.starts_with("HTTP/1.1 403"));
    let raw = tokio::net::TcpStream::connect(("127.0.0.1", f.port))
        .await
        .unwrap();
    assert!(f
        .client(false)
        .connect("localhost".try_into().unwrap(), raw)
        .await
        .is_err());
    let raw = tokio::net::TcpStream::connect(("127.0.0.1", f.port))
        .await
        .unwrap();
    assert!(f
        .client(true)
        .connect("wrong.invalid".try_into().unwrap(), raw)
        .await
        .is_err());
    f.shutdown().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn subnet_rejection_precedes_tls() {
    let f = Fixture::new("127.0.0.2/32").await;
    let raw = tokio::net::TcpStream::connect(("127.0.0.1", f.port))
        .await
        .unwrap();
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        f.client(true).connect("localhost".try_into().unwrap(), raw),
    )
    .await;
    assert!(matches!(result, Ok(Err(_))));
    f.shutdown().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_tls_and_header_clients_expire() {
    let f = Fixture::new("127.0.0.1/32").await;
    let mut raw = tokio::net::TcpStream::connect(("127.0.0.1", f.port))
        .await
        .unwrap();
    let start = std::time::Instant::now();
    let mut b = [0; 1];
    let n = tokio::time::timeout(Duration::from_secs(5), raw.read(&mut b))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(n, 0);
    assert!(start.elapsed() >= Duration::from_secs(2));
    let raw = tokio::net::TcpStream::connect(("127.0.0.1", f.port))
        .await
        .unwrap();
    let mut socket = f
        .client(true)
        .connect("localhost".try_into().unwrap(), raw)
        .await
        .unwrap();
    socket.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    let mut data = Vec::new();
    let result = tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut data)).await;
    assert!(result.is_ok());
    assert!(!String::from_utf8_lossy(&data).contains("200 OK"));
    f.shutdown().await;
}
