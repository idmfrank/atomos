use super::*;
use atomos_core::responses::decode_extended;
use atomos_tasks::attempts::Limits;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        OnceLock,
    },
};
use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
use tokio_rustls::{rustls::ServerConfig, TlsAcceptor};

const LIMITS: Limits = Limits {
    task_calls: 1,
    total_calls: 1,
    task_cost: 512,
    total_cost: 512,
};
const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nX-Request-ID: req_test\r\n";
const TEXT: &str = include_str!("../../atomos-core/tests/fixtures/responses-text.sse");
const REASON: &str = include_str!("../../atomos-core/tests/fixtures/responses-reasoning.sse");
const REFUSE: &str = include_str!("../../atomos-core/tests/fixtures/responses-refusal.sse");
const OK: &str = concat!(include_str!("../fixtures/qualification.sse"), "\n");

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "atomos-provider-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn ledger(&self) -> Simulation {
        let mut ledger = Simulation::initialize(&self.0, "fixture", LIMITS, 1024 * 1024).unwrap();
        assert_eq!(ledger.submit("synthetic", 1).unwrap().id, 1);
        ledger.start(1, 2).unwrap();
        ledger
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Generate an ephemeral leaf and key in memory. Never use the machine's TLS files.
fn certificate(name: &str) -> (CertificateDer<'static>, TlsAcceptor) {
    let out = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=fixture",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
            "-addext",
            &format!("subjectAltName=DNS:{name}"),
            "-keyout",
            "-",
            "-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let cert = rustls_pemfile::certs(&mut &out.stdout[..])
        .next()
        .unwrap()
        .unwrap();
    let key = rustls_pemfile::private_key(&mut &out.stdout[..])
        .unwrap()
        .unwrap();
    let cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key)
        .unwrap();
    (cert, TlsAcceptor::from(Arc::new(cfg)))
}

fn client() -> (Rehearsal, DuplexStream, oneshot::Sender<()>, TlsAcceptor) {
    static SERVER: OnceLock<(CertificateDer<'static>, TlsAcceptor)> = OnceLock::new();
    let (fixture_root, server) = SERVER.get_or_init(|| certificate(HOST)).clone();
    let (stopper, stop) = oneshot::channel();
    let (peer, other) = duplex(8192);
    (
        Rehearsal {
            peer,
            fixture_root,
            simulated_grant_lifetime: Duration::from_secs(60),
            stop,
        },
        other,
        stopper,
        server,
    )
}

async fn request(
    server: TlsAcceptor,
    other: DuplexStream,
) -> tokio_rustls::server::TlsStream<DuplexStream> {
    let mut tls = server.accept(other).await.unwrap();
    assert_eq!(tls.get_ref().1.server_name(), Some(HOST));
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        assert!(bytes.len() < 4096);
        bytes.push(tls.read_u8().await.unwrap());
    }
    let headers = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
    assert!(headers.starts_with("post /v1/responses http/1.1\r\n"));
    for line in [
        "host: api.openai.com",
        "authorization: bearer synthetic-fixture",
        "accept: text/event-stream",
        "accept-encoding: identity",
        "content-type: application/json",
    ] {
        assert!(headers.lines().any(|h| h == line));
    }
    let mut body = vec![0; BODY.len()];
    tls.read_exact(&mut body).await.unwrap();
    // Independent digest from the reviewed, account-free preview.
    assert_eq!(
        format!("{:x}", Sha256::digest(&body)),
        "a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79"
    );
    tls
}

fn response(head: &str, body: &str) -> String {
    format!("{head}Content-Length: {}\r\n\r\n{body}", body.len())
}

async fn exchange(s: &mut Simulation, reply: &str) -> Report {
    let (client, other, _keep, server) = client();
    let serve = async {
        let mut tls = request(server, other).await;
        for chunk in reply.as_bytes().chunks(137) {
            if tls.write_all(chunk).await.is_err() {
                break;
            }
        }
        let _ = tls.shutdown().await;
    };
    let (report, ()) = tokio::join!(client.run(s, 1, 3), serve);
    report
}

#[test]
fn existing_profiles_match_on_fragmented_data() {
    for input in [TEXT, REASON, REFUSE] {
        let expected = decode_extended(input.as_bytes(), || false).0.unwrap();
        let tagged = input.replace(
            "\"object\":\"response\"",
            "\"object\":\"response\",\"model\":\"gpt-6.3-astra\"",
        );
        for width in [1, 3, 257, 8192] {
            let mut stream = Stream::new(MODEL);
            for chunk in tagged.as_bytes().chunks(width) {
                stream.push(chunk).unwrap();
            }
            assert_eq!(stream.finish().unwrap(), expected);
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn verified_once_then_reopened() {
    let dir = Fixture::new();
    let mut s = dir.ledger();
    let mut wire = format!("{HEAD}Transfer-Encoding: chunked\r\n\r\n");
    for b in OK.as_bytes() {
        wire.push_str(&format!("1\r\n{}\r\n", *b as char));
    }
    wire.push_str("0\r\n\r\n");
    let r = exchange(&mut s, &wire).await;
    assert_eq!(r.outcome, Outcome::Verified);
    assert_eq!(r.reference_sha256, Some(Sha256::digest(b"req_test").into()));
    assert_eq!(
        r.usage,
        Some(Usage {
            input: 35,
            cached_input: 10,
            output: 12,
            reasoning_output: 4
        })
    );
    assert_eq!(s.status(attempt(1)).unwrap().phase, Phase::Delivered);
    drop(s);
    let mut s = Simulation::open(&dir.0, "fixture", LIMITS, 100000).unwrap();
    let (c, mut other, _keep, _) = client();
    assert_eq!(
        c.run(&mut s, 1, 100001).await.outcome,
        Outcome::AlreadyAttempted
    );
    assert_eq!(other.read(&mut [0]).await.unwrap(), 0);
    let totals = s.totals().unwrap();
    assert_eq!((totals.calls, totals.held, totals.spent), (1, 0, 108));
}

#[tokio::test(flavor = "current_thread")]
async fn no_delivery_on_wrong_text_missing_reference_refusal_or_overrun() {
    for (wire, expected, cost) in [
        (
            response(HEAD, &OK.replace("\"5\"", "\"6\"")),
            Outcome::UnexpectedAnswer,
            108,
        ),
        (
            response(&HEAD.replace("X-Request-ID: req_test\r\n", ""), OK),
            Outcome::MissingReference,
            108,
        ),
        (
            response(
                HEAD,
                &REFUSE.replace(
                    "\"object\":\"response\"",
                    "\"object\":\"response\",\"model\":\"gpt-6.3-astra\"",
                ),
            ),
            Outcome::Refusal,
            108,
        ),
        (
            response(
                HEAD,
                &OK.replace("tokens\":12", "tokens\":65")
                    .replace("tokens\":47", "tokens\":100"),
            ),
            Outcome::Overrun,
            320,
        ),
    ] {
        let dir = Fixture::new();
        let mut s = dir.ledger();
        let r = exchange(&mut s, &wire).await;
        assert_eq!(r.outcome, expected);
        let status = s.status(attempt(1)).unwrap();
        assert_eq!(status.actual, Some(cost));
        assert_ne!(status.phase, Phase::Delivered);
        assert!(!format!("{r:?}").contains("req_test"));
    }
}

fn with_model(s: &str) -> String {
    s.replace(
        "\"object\":\"response\"",
        "\"object\":\"response\",\"model\":\"gpt-6.3-astra\"",
    )
}

#[tokio::test(flavor = "current_thread")]
async fn errors_are_bounded_and_ambiguous_attempts_never_replay() {
    for (wire, expected) in [
        (
            response(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: https://example.invalid/\r\n",
                "",
            ),
            Outcome::Http,
        ),
        (
            response("HTTP/1.1 401 Unauthorized\r\n", "private diagnostic"),
            Outcome::Provider(Failure::Authorization),
        ),
        (
            response("HTTP/1.1 429 Slow Down\r\n", "private diagnostic"),
            Outcome::Provider(Failure::RateLimited),
        ),
        (
            response("HTTP/1.1 503 Unavailable\r\n", ""),
            Outcome::Provider(Failure::Unavailable),
        ),
        (
            response("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n", OK),
            Outcome::Media,
        ),
        (
            response("HTTP/1.1 200 OK\r\nContent-Type:\r\n", OK),
            Outcome::Media,
        ),
        (
            response("HTTP/1.1 200 OK\r\nContent-Encoding: br\r\n", OK),
            Outcome::Media,
        ),
        (
            response("HTTP/1.1 200 OK\r\n", ""),
            Outcome::Stream(DecodeError::MissingTerminal),
        ),
        (
            response(
                "HTTP/1.1 200 OK\r\n",
                &OK.replace("total_tokens\":47", "total_tokens\":48"),
            ),
            Outcome::Stream(DecodeError::Usage),
        ),
        (
            response(
                "HTTP/1.1 200 OK\r\n",
                &OK.replace("gpt-6.3-astra", "wrong-model"),
            ),
            Outcome::Stream(DecodeError::Protocol),
        ),
        (
            response(&format!("{HEAD}Content-Encoding: gzip\r\n"), OK),
            Outcome::Media,
        ),
        (
            response(&format!("{HEAD}Content-Type: text/event-stream\r\n"), OK),
            Outcome::Media,
        ),
        (
            response(&HEAD.replace("utf-8", "utf-16"), OK),
            Outcome::Media,
        ),
        (
            response(
                HEAD,
                OK.split("data: {\"type\":\"response.completed")
                    .next()
                    .unwrap(),
            ),
            Outcome::Stream(DecodeError::MissingTerminal),
        ),
        (
            response(HEAD, &OK.replace("total_tokens\":47", "total_tokens\":48")),
            Outcome::Stream(DecodeError::Usage),
        ),
        (
            response(HEAD, &OK.replace("gpt-6.3-astra", "wrong-model")),
            Outcome::Stream(DecodeError::Protocol),
        ),
        (
            response(HEAD, &OK.replace("\"store\":false", "\"store\":true")),
            Outcome::Stream(DecodeError::Protocol),
        ),
        (
            response(
                HEAD,
                &OK.replace("\"type\":\"message\"", "\"type\":\"function_call\""),
            ),
            Outcome::Stream(DecodeError::Unsupported),
        ),
        (
            response(HEAD, &format!("{OK}{OK}")),
            Outcome::Stream(DecodeError::Protocol),
        ),
        (
            response(HEAD, &": padding\n\n".repeat(24000)),
            Outcome::Stream(DecodeError::Limit),
        ),
        (
            format!("{HEAD}Content-Length: {}\r\n\r\n{OK}", OK.len() + 1),
            Outcome::Http,
        ),
    ] {
        let dir = Fixture::new();
        let mut s = dir.ledger();
        let r = exchange(&mut s, &wire).await;
        assert_eq!(r.outcome, expected);
        assert!(!format!("{r:?}").contains("private diagnostic"));
        assert_eq!(r.usage, None);
        drop(s);
        let mut reopened = Simulation::open(&dir.0, "fixture", LIMITS, 100000).unwrap();
        let status = reopened.status(attempt(1)).unwrap();
        assert_eq!(
            (status.phase, status.reserved, status.actual),
            (Phase::Unknown, 512, None)
        );
        let (c, mut peer, _keep, _) = client();
        assert_eq!(
            c.run(&mut reopened, 1, 100001).await.outcome,
            Outcome::AlreadyAttempted
        );
        assert_eq!(peer.read(&mut [0]).await.unwrap(), 0);
        assert_eq!(reopened.totals().unwrap().held, 512);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn streamed_errors_and_incomplete_are_not_success() {
    let prefix = OK
        .split("data: {\"type\":\"response.output_item.added")
        .next()
        .unwrap();
    let failed = r#"data: {"type":"response.failed","sequence_number":2,"response":{"id":"resp_test","object":"response","status":"failed","error":{"code":"subscription_sharing_usage_limit_exceeded","message":"private diagnostic"},"usage":null}}"#;
    let incomplete = r#"data: {"type":"response.incomplete","sequence_number":2,"response":{"id":"resp_test","object":"response","status":"incomplete","usage":{"input_tokens":35,"output_tokens":12,"total_tokens":47,"input_tokens_details":{"cached_tokens":10},"output_tokens_details":{"reasoning_tokens":4}}}}"#;
    for (event, failure, phase, spent) in [
        (failed, Failure::RateLimited, Phase::Unknown, 0),
        (incomplete, Failure::Incomplete, Phase::Suppressed, 108),
    ] {
        let dir = Fixture::new();
        let mut s = dir.ledger();
        let wire = response(HEAD, &format!("{prefix}{}\n\n", with_model(event)));
        let r = exchange(&mut s, &wire).await;
        assert_eq!(r.outcome, Outcome::Provider(failure));
        assert_eq!(s.status(attempt(1)).unwrap().phase, phase);
        assert_eq!(s.totals().unwrap().spent, spent);
    }
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn deadline_and_cancellation_before_or_after_send() {
    for cancel in [false, true] {
        let dir = Fixture::new();
        let mut s = dir.ledger();
        let (c, _other, stop, _) = client();
        if cancel {
            stop.send(()).unwrap();
        }
        let expected = if cancel {
            Outcome::Cancelled
        } else {
            Outcome::Timeout
        };
        assert_eq!(c.run(&mut s, 1, 3).await.outcome, expected);
        assert_eq!(s.totals().unwrap().calls, 0);

        let (c, other, stop, server) = client();
        let stall = async {
            let mut tls = request(server, other).await;
            let data = format!("{HEAD}Content-Length: {}\r\n\r\n{OK}", OK.len() + 5);
            tls.write_all(data.as_bytes()).await.unwrap();
            tokio::task::yield_now().await;
            if cancel {
                stop.send(()).unwrap();
            }
            let _ = tls.read(&mut [0]).await;
        };
        let (r, _) = tokio::join!(c.run(&mut s, 1, 3), stall);
        assert_eq!(r.outcome, expected);
        assert_eq!(s.status(attempt(1)).unwrap().phase, Phase::Unknown);
        assert_eq!(s.totals().unwrap().held, 512);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn verify_host_and_trust_and_require_sufficient_lifetime() {
    let dir = Fixture::new();
    let mut s = dir.ledger();
    for wrong_name in [true, false] {
        let (mut c, other, _keep, _) = client();
        let (root, server) = certificate(if wrong_name { "wrong.invalid" } else { HOST });
        if wrong_name {
            c.fixture_root = root;
        }
        let (r, _) = tokio::join!(c.run(&mut s, 1, 3), server.accept(other));
        assert_eq!(r.outcome, Outcome::Tls);
    }
    let (mut c, mut peer, _keep, _) = client();
    c.simulated_grant_lifetime = DEADLINE;
    assert_eq!(c.run(&mut s, 1, 3).await.outcome, Outcome::Expired);
    assert_eq!(peer.read(&mut [0]).await.unwrap(), 0);
    assert_eq!(s.totals().unwrap().calls, 0);
}

#[tokio::test(flavor = "current_thread")]
async fn budget_denial_writes_no_http_request() {
    let dir = Fixture::new();
    let limits = Limits {
        task_cost: 511,
        ..LIMITS
    };
    let mut s = Simulation::initialize(&dir.0, "fixture", limits, 1024 * 1024).unwrap();
    s.submit("synthetic", 1).unwrap();
    s.start(1, 2).unwrap();
    let (c, peer, _keep, server) = client();
    let serve = async {
        // The TLS handshake may complete, but the rejected reservation must
        // never reach the HTTP sender.
        if let Ok(mut tls) = server.accept(peer).await {
            assert!(!matches!(tls.read(&mut [0]).await,Ok(n) if n>0));
        }
    };
    let (r, ()) = tokio::join!(c.run(&mut s, 1, 3), serve);
    assert_eq!(r.outcome, Outcome::Accounting);
    assert_eq!(s.totals().unwrap().calls, 0);
}

#[test]
fn decoder_cannot_resume_after_rejection() {
    for bad in [
        OK.replace(
            "\"cached_tokens\":10",
            "\"cached_tokens\":10,\"cache_write_tokens\":1",
        ),
        OK.replace(
            "\"role\":\"assistant\"",
            "\"role\":\"assistant\",\"role\":\"assistant\"",
        ),
        format!("{OK}data: {{}}\n\n"),
    ] {
        let mut stream = Stream::new(MODEL);
        assert!(stream.push(bad.as_bytes()).is_err());
        assert!(stream.push(OK.as_bytes()).is_err());
        assert!(stream.finish().is_err());
    }
}

#[tokio::test(flavor = "current_thread")]
async fn untyped_stream_requires_terminal_usage_and_independent_request_reference() {
    for (head, expected, phase) in [
        (
            "HTTP/1.1 200 OK\r\n",
            Outcome::MissingReference,
            Phase::Suppressed,
        ),
        (
            "HTTP/1.1 200 OK\r\nX-Request-ID: req_test\r\n",
            Outcome::Verified,
            Phase::Delivered,
        ),
    ] {
        let dir = Fixture::new();
        let mut s = dir.ledger();
        let report = exchange(&mut s, &response(head, OK)).await;
        assert_eq!(report.outcome, expected);
        assert_eq!(
            report.usage,
            Some(Usage {
                input: 35,
                cached_input: 10,
                output: 12,
                reasoning_output: 4
            })
        );
        assert_eq!(
            report.reference_sha256.is_some(),
            expected == Outcome::Verified
        );
        assert_eq!(s.status(attempt(1)).unwrap().phase, phase);
        assert_eq!(s.totals().unwrap().spent, 108);
    }
}

#[test]
fn optional_done_requires_a_complete_validated_answer_and_eof() {
    let marker = "data: [DONE]\n\n";
    for suffix in [marker, "data:[DONE]\r\n\r\n"] {
        let mut stream = Stream::new(MODEL);
        for byte in format!("{OK}{suffix}").as_bytes().chunks(1) {
            stream.push(byte).unwrap();
        }
        assert_eq!(stream.diagnostics().validated_events, 9);
        let result = stream.finish().unwrap();
        assert_eq!(result.text, "5");
        assert!(
            matches!(result.terminal, ExtendedTerminal::Completed(u) if u.input == 35 && u.output == 12)
        );
    }
    for bad in [
        marker.to_string(),
        format!("{marker}{OK}"),
        format!("{OK}{marker}{marker}"),
        format!("{OK}{marker}data: {{}}\n\n"),
        format!("{OK}{marker}data: partial"),
        format!("{OK}event: error\n{marker}"),
        format!("{OK}data: [DONE]\n"),
        format!("{OK}data: [DONE]extra\n\n"),
        format!(
            "{}{marker}",
            OK.replace("\"total_tokens\":47", "\"total_tokens\":0")
        ),
        format!("{}{marker}", OK.replace(MODEL, "other")),
    ] {
        let mut stream = Stream::new(MODEL);
        assert!(stream
            .push(bad.as_bytes())
            .and_then(|_| stream.finish())
            .is_err());
    }
}

#[tokio::test(flavor = "current_thread")]
async fn done_marker_cannot_supply_a_request_reference() {
    let dir = Fixture::new();
    let mut s = dir.ledger();
    let body = format!("{OK}data: [DONE]\n\n");
    let report = exchange(&mut s, &response("HTTP/1.1 200 OK\r\n", &body)).await;
    assert_eq!(report.outcome, Outcome::MissingReference);
    assert!(report.reference_sha256.is_none());
    assert_eq!(s.status(attempt(1)).unwrap().phase, Phase::Suppressed);
    assert_eq!(s.totals().unwrap().spent, 108);
}
