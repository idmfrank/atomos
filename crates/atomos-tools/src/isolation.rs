//! Mandatory runner isolation. No compatibility downgrade or runtime bypass.
use crate::{Error, Result, Workspace};
use landlock::{
    Access, AccessFs, CompatLevel, Compatible, PathBeneath, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus, ABI,
};
use nix::sys::{
    resource::{setrlimit, Resource},
    signal::{pthread_sigmask, SigSet, SigmaskHow, Signal},
};
use std::{
    collections::BTreeMap,
    fs,
    sync::{atomic::AtomicBool, Arc},
};

/// Only pipes, the caller's terminal, and /dev/null are protocol transports.
/// Resolve the kernel FD link without touching a possible remote filesystem.
pub fn check_stdio() -> Result<()> {
    for fd in 0..=2 {
        let link = fs::read_link(format!("/proc/self/fd/{fd}"))?;
        let name = link.to_str().ok_or(Error::Denied)?;
        let pipe = name
            .strip_prefix("pipe:[")
            .and_then(|v| v.strip_suffix(']'))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let terminal = name
            .strip_prefix("/dev/pts/")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            || name == "/dev/tty";
        if !pipe && !terminal && name != "/dev/null" {
            return Err(Error::Denied);
        }
    }
    Ok(())
}
pub fn startup() -> Result<()> {
    let shutdown = Arc::new(AtomicBool::new(true));
    for (signal, code) in [
        (libc::SIGALRM, 124),
        (libc::SIGTERM, 143),
        (libc::SIGINT, 130),
    ] {
        signal_hook::flag::register_conditional_shutdown(signal, code, shutdown.clone())
            .map_err(|_| Error::Unsupported)?;
    }
    let mut signals = SigSet::empty();
    signals.add(Signal::SIGALRM);
    signals.add(Signal::SIGTERM);
    signals.add(Signal::SIGINT);
    pthread_sigmask(SigmaskHow::SIG_UNBLOCK, Some(&signals), None)
        .map_err(|_| Error::Unsupported)?;
    nix::unistd::alarm::set(5);
    if rustix::process::getuid().as_raw() == 0
        || rustix::process::geteuid() != rustix::process::getuid()
    {
        return Err(Error::Denied);
    }
    let status = fs::read_to_string("/proc/self/status")?;
    for name in ["CapInh:", "CapPrm:", "CapEff:", "CapAmb:"] {
        let value = status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .ok_or(Error::Unsupported)?
            .trim();
        if u64::from_str_radix(value, 16).map_err(|_| Error::Unsupported)? != 0 {
            return Err(Error::Denied);
        }
    }
    if fs::read_dir("/proc/self/task")?.count() != 1 {
        return Err(Error::Denied);
    }
    check_stdio()?;
    let numbers: Vec<_> = fs::read_dir("/proc/self/fd")?
        .map(|p| p.map(|p| p.file_name()))
        .collect::<std::io::Result<_>>()?;
    for name in numbers {
        if let Some(fd) = name.to_str().and_then(|n| n.parse::<u32>().ok()) {
            if fd > 2 && fs::read_link(format!("/proc/self/fd/{fd}")).is_ok() {
                return Err(Error::Denied);
            }
        }
    }
    for (resource, value) in [
        (Resource::RLIMIT_AS, 128 * 1024 * 1024),
        (Resource::RLIMIT_NOFILE, 64),
        (Resource::RLIMIT_FSIZE, 65536),
        (Resource::RLIMIT_CPU, 2),
        (Resource::RLIMIT_CORE, 0),
    ] {
        setrlimit(resource, value, value).map_err(|_| Error::Unsupported)?;
    }
    Ok(())
}
pub fn restrict(workspace: &Workspace) -> Result<()> {
    let handled = AccessFs::from_all(ABI::V3);
    let allowed = AccessFs::ReadFile
        | AccessFs::ReadDir
        | AccessFs::WriteFile
        | AccessFs::MakeReg
        | AccessFs::MakeDir
        | AccessFs::RemoveFile
        | AccessFs::RemoveDir
        | AccessFs::Refer
        | AccessFs::Truncate;
    let status = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(handled)
        .map_err(|_| Error::Unsupported)?
        .create()
        .map_err(|_| Error::Unsupported)?
        .add_rule(PathBeneath::new(&workspace.root, allowed))
        .map_err(|_| Error::Unsupported)?
        .restrict_self()
        .map_err(|_| Error::Unsupported)?;
    if status.ruleset != RulesetStatus::FullyEnforced || !status.no_new_privs {
        return Err(Error::Unsupported);
    }
    // An allowlist prevents networking, exec/fork, io_uring, privilege/mount
    // changes, process signalling/inspection and alternate syscall-family bypasses.
    let permitted = [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_close,
        libc::SYS_fstat,
        libc::SYS_newfstatat,
        libc::SYS_statx,
        libc::SYS_lseek,
        libc::SYS_pread64,
        libc::SYS_pwrite64,
        libc::SYS_fsync,
        libc::SYS_fdatasync,
        libc::SYS_openat,
        libc::SYS_openat2,
        libc::SYS_fcntl,
        libc::SYS_flock,
        libc::SYS_mkdirat,
        libc::SYS_renameat2,
        libc::SYS_unlinkat,
        libc::SYS_getdents64,
        libc::SYS_readlinkat,
        libc::SYS_dup,
        libc::SYS_dup3,
        libc::SYS_fstatfs,
        libc::SYS_statfs,
        libc::SYS_mmap,
        libc::SYS_munmap,
        libc::SYS_mprotect,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_rt_sigreturn,
        libc::SYS_restart_syscall,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_getuid,
        libc::SYS_geteuid,
        libc::SYS_getgid,
        libc::SYS_getegid,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_sigaltstack,
    ];
    let map: BTreeMap<i64, Vec<seccompiler::SeccompRule>> =
        permitted.into_iter().map(|n| (n, vec![])).collect();
    let filter: seccompiler::BpfProgram = seccompiler::SeccompFilter::new(
        map,
        seccompiler::SeccompAction::Errno(libc::EPERM as u32),
        seccompiler::SeccompAction::Allow,
        std::env::consts::ARCH
            .try_into()
            .map_err(|_| Error::Unsupported)?,
    )
    .map_err(|_| Error::Unsupported)?
    .try_into()
    .map_err(|_| Error::Unsupported)?;
    seccompiler::apply_filter(&filter).map_err(|_| Error::Unsupported)?;
    Ok(())
}

/// Opt-in child entry: remove authority, close inherited handles and die with
/// the spawning process. This can only tighten the ordinary mandatory sandbox.
pub fn prepare_child(parent: u32) -> Result<()> {
    if fs::read_dir("/proc/self/task")?.count() != 1
        || rustix::process::getuid().as_raw() == 0
        || rustix::process::getuid() != rustix::process::geteuid()
        || rustix::process::getppid().map(|p| p.as_raw_pid() as u32) != Some(parent)
    {
        return Err(Error::Denied);
    }
    rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::KILL))?;
    rustix::thread::set_no_new_privs(true)?;
    rustix::thread::clear_ambient_capability_set()?;
    let empty = rustix::thread::CapabilitySet::empty();
    rustix::thread::set_capabilities(
        None,
        rustix::thread::CapabilitySets {
            effective: empty,
            permitted: empty,
            inheritable: empty,
        },
    )?;
    if rustix::process::getppid().map(|p| p.as_raw_pid() as u32) != Some(parent) {
        return Err(Error::Denied);
    }
    let extra: Vec<i32> = fs::read_dir("/proc/self/fd")?
        .filter_map(|p| p.ok()?.file_name().to_str()?.parse().ok())
        .filter(|n| *n > 2)
        .collect();
    // The directory iterator is dropped and the fresh child is single-threaded;
    // no live Rust-owned resource references these inherited raw descriptors.
    for fd in extra {
        let _ = nix::unistd::close(fd);
    }
    Ok(())
}

/// A service client receives only its connected broker channel and stdio.
/// Deny all later filesystem access and socket/process creation.
pub fn restrict_channel() -> Result<()> {
    let status = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V3))
        .map_err(|_| Error::Unsupported)?
        .create()
        .map_err(|_| Error::Unsupported)?
        .restrict_self()
        .map_err(|_| Error::Unsupported)?;
    if status.ruleset != RulesetStatus::FullyEnforced || !status.no_new_privs {
        return Err(Error::Unsupported);
    }
    let permitted = [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_close,
        libc::SYS_recvfrom,
        libc::SYS_sendto,
        libc::SYS_shutdown,
        libc::SYS_poll,
        libc::SYS_ppoll,
        libc::SYS_fcntl,
        libc::SYS_mmap,
        libc::SYS_munmap,
        libc::SYS_mprotect,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_rt_sigreturn,
        libc::SYS_restart_syscall,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_sigaltstack,
    ];
    let map: BTreeMap<i64, Vec<seccompiler::SeccompRule>> =
        permitted.into_iter().map(|n| (n, vec![])).collect();
    let filter: seccompiler::BpfProgram = seccompiler::SeccompFilter::new(
        map,
        seccompiler::SeccompAction::Errno(libc::EPERM as u32),
        seccompiler::SeccompAction::Allow,
        std::env::consts::ARCH
            .try_into()
            .map_err(|_| Error::Unsupported)?,
    )
    .map_err(|_| Error::Unsupported)?
    .try_into()
    .map_err(|_| Error::Unsupported)?;
    seccompiler::apply_filter(&filter).map_err(|_| Error::Unsupported)?;
    Ok(())
}
