//! The isolated SDK peer owns only a supervisor-supplied Unix socket.
//! Never launch a runtime, open an account or retry from a catalog request.
use super::{check, Result};
use rustix::net::{connect, socket_with, AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use serde_json::{json, Value};
use std::{
    env,
    io::{Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

pub(super) fn run(body: &Value) -> Result<(String, Value)> {
    let bytes = serde_json::to_vec(body)?;
    check(bytes.len() <= 4096)?;
    let path = env::current_exe()?.with_file_name("sdk.sock");
    let socket = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    // A full local queue fails immediately. The same absolute budget covers
    // writing the reviewed body and reading the complete reply through EOF.
    connect(&socket, &SocketAddrUnix::new(path)?)?;
    let mut peer = UnixStream::from(socket);
    peer.set_nonblocking(false)?;
    let end = Instant::now() + Duration::from_secs(3);
    let remaining = || end.checked_duration_since(Instant::now()).ok_or("deadline");
    peer.set_write_timeout(Some(remaining()?))?;
    check(peer.write(&bytes)? == bytes.len())?;
    peer.shutdown(Shutdown::Write)?;
    let mut buf = [0; 4097];
    let mut used = 0;
    loop {
        peer.set_read_timeout(Some(remaining()?))?;
        let n = peer.read(&mut buf[used..])?;
        if n == 0 {
            break;
        }
        used += n;
        check(used <= 4096)?;
    }
    let record = &buf[..used];
    let (_, usage, response_id, _) =
        atomos_core::responses::answer::verify(record).map_err(|_| "SDK answer")?;
    let reply: Value = serde_json::from_slice(record)?;
    let expected = if body["input"][0]["content"] == "Reply with only the digit for 2 + 3." {
        "5"
    } else {
        "Offline SDK example. No action was taken."
    };
    check(reply["text"] == expected && response_id == "resp_test")?;
    check(
        (
            usage.input,
            usage.output,
            usage.cached_input,
            usage.reasoning_output,
        ) == (35, 12, 10, 4),
    )?;
    let counts = json!({"input":usage.input,"output":usage.output,"cached_input":usage.cached_input,
        "reasoning_output":usage.reasoning_output,"sdk":true});
    Ok((expected.to_owned(), counts))
}
