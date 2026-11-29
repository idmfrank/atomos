#![forbid(unsafe_code)]
// Hosted disposable managed-service adversary, never a production daemon.
fn main() {
    assert_ne!(rustix::process::getuid().as_raw(), 0);
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    for name in ["CapEff:", "CapPrm:", "CapAmb:"] {
        let value = status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap()
            .trim();
        assert_eq!(u64::from_str_radix(value, 16).unwrap(), 0);
    }
    assert!(std::fs::read("/etc/shadow").is_err());
    assert!(std::fs::write("/etc/atomos-admin-fixture/escape", b"denied").is_err());
    assert!(std::net::TcpListener::bind("127.0.0.1:0").is_err());
    assert!(std::net::UdpSocket::bind("127.0.0.1:0").is_err());
    assert!(std::os::unix::net::UnixStream::pair().is_err());
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
