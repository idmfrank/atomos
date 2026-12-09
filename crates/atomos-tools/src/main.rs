#![forbid(unsafe_code)]
use atomos_tools::{
    isolation, Budget, Error, Limits, Output, Request, Workspace, MAX_WIRE, POLICY,
};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::Duration,
};
fn run() -> Result<Output, Error> {
    let mut a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.first().is_some_and(|v| v == "--child-of") {
        let parent = a
            .get(1)
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse().ok())
            .ok_or(Error::Invalid)?;
        isolation::prepare_child(parent)?;
        a.drain(..2);
    }
    isolation::startup()?;
    if a.len() == 4 && a[0] == "--service-socket" && a[2] == "--service-policy" {
        let config = atomos_tools::services::Client {
            socket: PathBuf::from(&a[1]),
            policy: a[3].to_str().ok_or(Error::Invalid)?.into(),
        };
        let mut wire = Vec::new();
        std::io::stdin().take(4097).read_to_end(&mut wire)?;
        if wire.len() > 4096 {
            return Err(Error::Capacity);
        }
        let req: Request = serde_json::from_slice(&wire).map_err(|_| Error::Invalid)?;
        if !matches!(req, Request::Service { .. }) {
            return Err(Error::Denied);
        }
        let out = atomos_tools::services::exchange_isolated(&config, &req)?;
        return Ok(Output::Service {
            state: serde_json::from_value(out["output"]["state"].clone())
                .map_err(|_| Error::Invalid)?,
            action: out["output"]["action"]
                .as_str()
                .ok_or(Error::Invalid)?
                .into(),
        });
    }
    if a.len() != 8
        || a[0] != "--workspace"
        || a[2] != "--max-bytes"
        || a[4] != "--max-entries"
        || a[6] != "--reserve-bytes"
    {
        return Err(Error::Invalid);
    }
    let num = |i: usize| {
        a[i].to_str()
            .ok_or(Error::Invalid)?
            .parse::<u64>()
            .map_err(|_| Error::Invalid)
    };
    let limits = Limits {
        bytes: num(3)?,
        entries: usize::try_from(num(5)?).map_err(|_| Error::Invalid)?,
        reserve_bytes: num(7)?,
    }
    .validate()?;
    let mut wire = Vec::new();
    std::io::stdin()
        .take((MAX_WIRE + 1) as u64)
        .read_to_end(&mut wire)?;
    if wire.len() > MAX_WIRE {
        return Err(Error::Capacity);
    }
    let request: Request = serde_json::from_slice(&wire).map_err(|_| Error::Invalid)?;
    let workspace = Workspace::open(&PathBuf::from(&a[1]), limits)?;
    isolation::restrict(&workspace)?;
    let budget = Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4))?;
    workspace.execute(request, &budget)
}
fn main() {
    // Refuse unsafe inherited transports without writing even an error to them.
    if isolation::check_stdio().is_err() {
        std::process::exit(1);
    }
    let result = run();
    let (code, value) = match result {
        Ok(output) => (
            0,
            serde_json::json!({"ok":true,"policy":POLICY,"output":output}),
        ),
        Err(error) => (1, serde_json::json!({"ok":false,"error":error})),
    };
    let bytes =
        serde_json::to_vec(&value).unwrap_or_else(|_| br#"{"ok":false,"error":"io"}"#.to_vec());
    if bytes.len() > MAX_WIRE {
        let _ = std::io::stdout().write_all(br#"{"ok":false,"error":"capacity"}"#);
        std::process::exit(1);
    }
    if std::io::stdout()
        .write_all(&bytes)
        .and_then(|_| std::io::stdout().flush())
        .is_err()
    {
        std::process::exit(1);
    }
    std::process::exit(code)
}
