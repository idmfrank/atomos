#![forbid(unsafe_code)]
//! Single-owner HTTPS control plane. Never a privileged executor.
mod auth;
mod config;
mod web;

use atomos_tasks::worker::Worker;
use config::Config;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::Semaphore, task::JoinSet};
use tokio_rustls::{rustls, TlsAcceptor};

async fn run(c: Config) -> Result<(), ()> {
    let cert = config::private_file(&c.cert, 64 * 1024)?;
    let key = config::private_file(&c.key, 64 * 1024)?;
    let certs = rustls_pemfile::certs(&mut &cert[..])
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ())?;
    let key = rustls_pemfile::private_key(&mut &key[..])
        .map_err(|_| ())?
        .ok_or(())?;
    let tls = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|_| ())?;
    let listener = TcpListener::bind(c.bind).await.map_err(|_| ())?;
    let worker = if let Some(config) = c.tools.clone() {
        Worker::start_local(&c.store, &c.owner, config).map_err(|_| ())?
    } else { Worker::start(&c.store, &c.owner, Duration::from_millis(c.delay)).map_err(|_| ())? };
    let state = Arc::new(web::App::new(c, worker.handle())?);
    let acceptor = TlsAcceptor::from(Arc::new(tls));
    let capacity = Arc::new(Semaphore::new(16));
    let mut jobs = JoinSet::new();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| ())?;
    let mut int = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .map_err(|_| ())?;
    println!("READY synthetic={} https=1 pam=1", u8::from(state.config.tools.is_none()));
    loop {
        // Continuous client traffic must not starve detection of a failed actor.
        if state
            .handle
            .stop_flag()
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            break;
        }
        tokio::select! {
            _ = term.recv() => break,
            _ = int.recv() => break,
            _ = tokio::time::sleep(Duration::from_millis(100)) => { if state.handle.stop_flag().load(std::sync::atomic::Ordering::SeqCst) { break; } },
            _ = jobs.join_next(), if !jobs.is_empty() => {},
            incoming = listener.accept() => {
                let (socket, peer) = incoming.map_err(|_| ())?;
                if !state.config.allows(peer.ip()) { continue; }
                let Ok(permit) = capacity.clone().try_acquire_owned() else { continue; };
                let acceptor = acceptor.clone();
                let state = state.clone();
                jobs.spawn(async move {
                    let _permit = permit;
                    let Ok(Ok(socket)) = tokio::time::timeout(Duration::from_secs(3), acceptor.accept(socket)).await else { return; };
                    let service = service_fn(move |request| {
                        let state = state.clone();
                        async move { Ok::<_, Infallible>(web::serve(state, request).await) }
                    });
                    let mut http = http1::Builder::new();
                    http.keep_alive(false).max_headers(32).max_buf_size(16384)
                        .timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(3));
                    let _ = tokio::time::timeout(Duration::from_secs(15), http.serve_connection(TokioIo::new(socket), service)).await;
                });
            }
        }
    }
    drop(listener);
    // Request quiescence before aborting connections. No browser disconnect cancels a task.
    state.handle.request_stop();
    jobs.abort_all();
    while jobs.join_next().await.is_some() {}
    tokio::task::spawn_blocking(move || worker.join())
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--pam-check") {
        std::process::exit(if auth::pam_check().is_ok() { 0 } else { 1 });
    }
    if std::env::args().nth(1).as_deref() == Some("--initialize-local-store") {
        let result = Config::load().and_then(|c| {
            if c.tools.is_none() { return Err(()); }
            atomos_tools::check_local_filesystem(&c.store).map_err(|_|())?;
            atomos_tasks::Runtime::initialize(&c.store, &c.owner, atomos_tasks::local::POLICY, c.store_bytes.ok_or(())?).map_err(|_| ())?;
            Ok(())
        });
        if result.is_err() { eprintln!("Local task store initialization refused; existing data was preserved."); }
        std::process::exit(if result.is_ok() {0} else {1});
    }
    let result = Config::load().and_then(|c| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .enable_all()
            .build()
            .map_err(|_| ())?
            .block_on(run(c))
    });
    if result.is_err() {
        eprintln!(
            "Web service failed; inspect private configuration without sharing its contents."
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod transport_tests;
