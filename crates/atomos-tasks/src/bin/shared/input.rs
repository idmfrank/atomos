//! One EOF-terminated request from an owner-invoked command.
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::{
    io::{self, Read},
    time::{Duration, Instant},
};

pub(super) fn read_frame(limit: usize) -> io::Result<Vec<u8>> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let end = Instant::now() + Duration::from_secs(5);
    // Read one extra byte so an oversized request cannot be accepted as a prefix.
    let mut buf = vec![0; limit + 1];
    let mut used = 0;
    loop {
        let left = end
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        let wait = Timespec {
            tv_sec: left.as_secs() as _,
            tv_nsec: left.subsec_nanos() as _,
        };
        if poll(&mut [PollFd::new(&stdin, PollFlags::IN)], Some(&wait))? == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let n = input.read(&mut buf[used..])?;
        if n == 0 {
            buf.truncate(used);
            return Ok(buf);
        }
        used += n;
        if used > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
}
