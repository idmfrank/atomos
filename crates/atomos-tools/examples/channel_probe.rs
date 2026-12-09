#![forbid(unsafe_code)]
// Disposable positive/negative proof for the connected-channel sandbox.
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};
fn main() {
    atomos_tools::isolation::startup().unwrap();
    let (channel, mut peer) = UnixStream::pair().unwrap();
    channel
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let expected = vec![b'x'; 8192];
    peer.write_all(&expected).unwrap();
    peer.shutdown(std::net::Shutdown::Write).unwrap();
    drop(peer);
    atomos_tools::isolation::restrict_channel().unwrap();
    let mut bytes = Vec::new();
    let result = channel.take(16385).read_to_end(&mut bytes);
    assert!(result.is_ok(), "connected channel read failed: {result:?}");
    assert_eq!(bytes, expected);
    assert!(std::fs::read("/etc/passwd").is_err());
    assert!(std::net::TcpListener::bind("127.0.0.1:0").is_err());
    assert!(UnixStream::pair().is_err());
    assert!(std::process::Command::new("/usr/bin/true")
        .status()
        .is_err());
    println!("PASS: connected channel read; filesystem/socket/process creation denied");
}
