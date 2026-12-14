//! One synthetic Responses exchange over in-memory TLS. No socket, vault,
//! arbitrary prompt, runtime switch, tool execution or paid fallback.
#![forbid(unsafe_code)]

use atomos_core::{
    broker::{Failure, Usage},
    responses::{stream::Stream, DecodeError, ExtendedDecoded, ExtendedTerminal},
};
use atomos_tasks::attempts::{self, Attempt, Phase, Simulation};
use http_body_util::{BodyExt, Full};
use hyper::{body::Bytes, client::conn::http1, HeaderMap, Request};
use hyper_util::rt::TokioIo;
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tokio::{io::DuplexStream, sync::oneshot, time::Instant};
use tokio_rustls::{
    rustls::{pki_types::CertificateDer, ClientConfig, RootCertStore},
    TlsConnector,
};

const HOST: &str = "api.openai.com";
const MODEL: &str = "gpt-6.3-astra";
const BODY: &str = r#"{"model":"gpt-6.3-astra","input":[{"role":"user","content":"Reply with only the digit for 2 + 3."}],"reasoning":{"effort":"low"},"store":false,"stream":true}"#;
const DEADLINE: Duration = Duration::from_secs(30);

/// One attempt per disposable simulation store. The caps are accounting
/// fixtures, never instructions to the provider or an upper bound on billing.
pub fn attempt(task: i64) -> Attempt {
    Attempt {
        task,
        id: 1,
        input: 128,
        output: 64,
        tools: 0,
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Outcome {
    Verified,
    UnexpectedAnswer,
    Refusal,
    Provider(Failure),
    Expired,
    Cancelled,
    Timeout,
    Tls,
    Http,
    Media,
    MissingReference,
    Stream(DecodeError),
    AlreadyAttempted,
    Accounting,
    Overrun,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub outcome: Outcome,
    /// Correlate privately with x-request-id. Never echo a provider header.
    pub reference_sha256: Option<[u8; 32]>,
    /// None after send means unresolved, never zero.
    pub usage: Option<Usage>,
}

fn single<'a>(headers: &'a HeaderMap, key: &'static str) -> Option<&'a str> {
    let mut values = headers.get_all(key).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn reference(headers: &HeaderMap) -> Option<[u8; 32]> {
    let id = single(headers, "x-request-id")?;
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return None;
    }
    Some(Sha256::digest(id.as_bytes()).into())
}

fn permits_stream_decode(headers: &HeaderMap) -> bool {
    if headers.contains_key("content-encoding")
        && !single(headers, "content-encoding").is_some_and(|v| v.eq_ignore_ascii_case("identity"))
    {
        return false;
    }
    let Some(media) = single(headers, "content-type") else {
        // This fixed POST requested streaming. Only absence allows the same
        // bounded decoder to proceed. Duplicate or invalid fields fail closed.
        return !headers.contains_key("content-type");
    };
    let mut fields = media.split(';').map(str::trim);
    if !fields
        .next()
        .unwrap_or_default()
        .eq_ignore_ascii_case("text/event-stream")
    {
        return false;
    }
    match fields.next() {
        None => true,
        Some(parameter) => {
            fields.next().is_none()
                && parameter.split_once('=').is_some_and(|(k, v)| {
                    k.trim().eq_ignore_ascii_case("charset")
                        && (v.trim().eq_ignore_ascii_case("utf-8")
                            || v.trim().eq_ignore_ascii_case("\"utf-8\""))
                })
        }
    }
}

fn http_error(code: u16) -> Outcome {
    match code {
        401 | 403 => Outcome::Provider(Failure::Authorization),
        429 => Outcome::Provider(Failure::RateLimited),
        400 | 404 | 422 => Outcome::Provider(Failure::Unsupported),
        500..=599 => Outcome::Provider(Failure::Unavailable),
        _ => Outcome::Http,
    }
}

fn interrupted(stop: &mut oneshot::Receiver<()>, deadline: Instant) -> Result<(), Outcome> {
    if !matches!(stop.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
        Err(Outcome::Cancelled)
    } else if Instant::now() >= deadline {
        Err(Outcome::Timeout)
    } else {
        Ok(())
    }
}

async fn receive(
    mut sender: http1::SendRequest<Full<Bytes>>,
    reference_sha256: &mut Option<[u8; 32]>,
) -> Result<ExtendedDecoded, Outcome> {
    let req = Request::post("/v1/responses")
        .header("host", HOST)
        .header("authorization", "Bearer synthetic-fixture")
        .header("content-type", "application/json")
        .header("accept", "text/event-stream")
        .header("accept-encoding", "identity")
        .header("connection", "close")
        .body(Full::new(Bytes::from_static(BODY.as_bytes())))
        .map_err(|_| Outcome::Http)?;
    let response = sender.send_request(req).await.map_err(|_| Outcome::Http)?;
    let h = response.headers();
    *reference_sha256 = reference(h);
    if response.status().as_u16() != 200 {
        return Err(http_error(response.status().as_u16()));
    }
    if !permits_stream_decode(h) {
        return Err(Outcome::Media);
    }
    let mut body = response.into_body();
    let mut stream = Stream::new(MODEL);
    while let Some(frame) = body.frame().await {
        let data = frame
            .map_err(|_| Outcome::Http)?
            .into_data()
            .map_err(|_| Outcome::Http)?;
        stream.push(&data).map_err(Outcome::Stream)?;
    }
    stream.finish().map_err(Outcome::Stream)
}

fn settle(ledger: &mut Simulation, a: Attempt, usage: Usage, now: i64) -> Result<(), Outcome> {
    let count = |n: u64| u32::try_from(n).map_err(|_| Outcome::Accounting);
    let measured = attempts::Usage {
        input: count(usage.input)?,
        cached: count(usage.cached_input)?,
        output: count(usage.output)?,
        reasoning: count(usage.reasoning_output)?,
        tools: 0,
    };
    match ledger.settle(a, measured, now) {
        Ok(Phase::Settled) => Ok(()),
        Ok(Phase::Overrun) => Err(Outcome::Overrun),
        _ => Err(Outcome::Accounting),
    }
}

/// The only transport accepted here is an in-memory duplex pair. The supplied
/// root belongs to the disposable peer. Closing the stop channel cancels work.
pub struct Rehearsal {
    pub peer: DuplexStream,
    pub fixture_root: CertificateDer<'static>,
    pub simulated_grant_lifetime: Duration,
    pub stop: oneshot::Receiver<()>,
}

impl Rehearsal {
    pub async fn run(self, ledger: &mut Simulation, task: i64, now_ms: i64) -> Report {
        let mut report = Report {
            outcome: Outcome::Accounting,
            reference_sha256: None,
            usage: None,
        };
        report.outcome = self
            .exchange(ledger, attempt(task), now_ms, &mut report)
            .await
            .err()
            .unwrap_or(Outcome::Verified);
        report
    }

    async fn exchange(
        mut self,
        ledger: &mut Simulation,
        a: Attempt,
        now_ms: i64,
        report: &mut Report,
    ) -> Result<(), Outcome> {
        let start = Instant::now();
        let deadline = start + DEADLINE;
        let now = || now_ms.saturating_add(start.elapsed().as_millis() as i64);
        interrupted(&mut self.stop, deadline)?;
        if self.simulated_grant_lifetime <= DEADLINE {
            return Err(Outcome::Expired);
        }
        match ledger.status(a) {
            Err(atomos_tasks::Error::Missing) => {}
            Ok(_) => return Err(Outcome::AlreadyAttempted),
            Err(_) => return Err(Outcome::Accounting),
        }
        let mut roots = RootCertStore::empty();
        roots.add(self.fixture_root).map_err(|_| Outcome::Tls)?;
        let config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(config));
        let handshake = async {
            let tls = connector
                .connect(HOST.try_into().map_err(|_| Outcome::Tls)?, self.peer)
                .await
                .map_err(|_| Outcome::Tls)?;
            http1::Builder::new()
                .max_headers(64)
                .max_buf_size(16384)
                .handshake(TokioIo::new(tls))
                .await
                .map_err(|_| Outcome::Http)
        };
        let (sender, connection) = tokio::select! {
            biased;
            _ = &mut self.stop => return Err(Outcome::Cancelled),
            _ = tokio::time::sleep_until(deadline) => return Err(Outcome::Timeout),
            result = handshake => result?,
        };

        interrupted(&mut self.stop, deadline)?;
        if !matches!(ledger.reserve(a, now()), Ok(Phase::Reserved)) {
            return Err(Outcome::Accounting);
        }
        let result = async {
            interrupted(&mut self.stop, deadline)?;
            ledger
                .simulate_send(a, now())
                .map_err(|_| Outcome::Accounting)?;
            interrupted(&mut self.stop, deadline)?;
            // Drop the HTTP driver with the exchange on timeout or cancellation.
            let drive = async {
                let response = receive(sender, &mut report.reference_sha256);
                tokio::pin!(response);
                tokio::select! {
                    biased;
                    result = &mut response => result,
                    // Require HTTP completion. The peer may already have closed
                    // before a reciprocal TLS close_notify can be written.
                    result = connection.without_shutdown() => {
                        result.map_err(|_| Outcome::Http)?;
                        response.await
                    }
                }
            };
            let decoded = tokio::select! {
                biased;
                _ = &mut self.stop => return Err(Outcome::Cancelled),
                _ = tokio::time::sleep_until(deadline) => return Err(Outcome::Timeout),
                result = drive => result?,
            };
            let (usage, outcome) = match decoded.terminal {
                ExtendedTerminal::Failed(f, None) => return Err(Outcome::Provider(f)),
                ExtendedTerminal::Failed(f, Some(u)) => (u, Outcome::Provider(f)),
                ExtendedTerminal::Refused(u) => (u, Outcome::Refusal),
                ExtendedTerminal::Completed(u) if decoded.text != "5" => {
                    (u, Outcome::UnexpectedAnswer)
                }
                ExtendedTerminal::Completed(u) => (u, Outcome::Verified),
            };
            report.usage = Some(usage);
            settle(ledger, a, usage, now())?;
            interrupted(&mut self.stop, deadline)?;
            if outcome != Outcome::Verified {
                return Err(outcome);
            }
            if report.reference_sha256.is_none() {
                return Err(Outcome::MissingReference);
            }
            ledger
                .deliver(a, true, now())
                .map_err(|_| Outcome::Accounting)?;
            Ok(())
        }
        .await;
        if result.is_err() {
            // Prevent any subsequent delivery while retaining unknown or known charges.
            ledger
                .cancel(a.task, now())
                .map_err(|_| Outcome::Accounting)?;
        }
        result
    }
}

#[cfg(test)]
mod tests;
