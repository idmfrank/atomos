"""Linux controls for disposable, offline execution. Fail closed on unsupported hosts."""

import ctypes as c
import errno
import os
import platform
import resource
import socket
from pathlib import Path

LIBC = c.CDLL(None, use_errno=True)
FILTER = c.CDLL("libseccomp.so.2")
FILTER.seccomp_init.restype = c.c_void_p
PERMIT = 0x7FFF0000
DENY = 0x50000 | errno.EPERM
READ, EXEC = 4 | 8, 1


def check(value):
    if value < 0:
        raise OSError(c.get_errno() if value == -1 else -value, "isolation unavailable")
    return value


def restrict(paths, port=None):
    # Linux x86_64 Landlock ABI 6. Include truncate, device ioctl and both scopes.
    if os.getuid() == 0 or platform.machine() != "x86_64":
        raise RuntimeError("unprivileged x86_64 Linux required")
    syscall = LIBC.syscall
    if check(syscall(444, 0, 0, 1)) < 6:
        raise RuntimeError("Landlock ABI 6 required")
    policy = (c.c_uint64 * 3)(0xFFFF, 3, 3)
    fd = check(syscall(444, c.byref(policy), c.sizeof(policy), 0))
    try:
        for path, rights in paths:
            handle = os.open(path, os.O_PATH | os.O_CLOEXEC)
            try:
                rule = (c.c_uint64 * 2)(rights, handle)
                check(syscall(445, fd, 1, c.byref(rule), 0))
            finally:
                os.close(handle)
        if port is not None:
            endpoint = (c.c_uint64 * 2)(2, port)
            check(syscall(445, fd, 2, c.byref(endpoint), 0))
        check(LIBC.prctl(38, 1, 0, 0, 0))  # no_new_privs
        check(syscall(446, fd, 0))
    finally:
        os.close(fd)


class Compare(c.Structure):
    _fields_ = [("arg", c.c_uint), ("op", c.c_uint), ("a", c.c_uint64), ("b", c.c_uint64)]


def filter_calls(names, *, allow_only=False, tcp=False):
    ctx = c.c_void_p(FILTER.seccomp_init(DENY if allow_only else PERMIT))
    if not ctx:
        raise RuntimeError("seccomp unavailable")
    try:
        for name in names.split():
            number = check(FILTER.seccomp_syscall_resolve_name(name.encode()))
            check(FILTER.seccomp_rule_add(ctx, PERMIT if allow_only else DENY, number, 0))
        if tcp:
            for rule in [Compare(0, 1, socket.AF_INET, 0), Compare(1, 7, 15, socket.SOCK_DGRAM),
                         Compare(1, 7, 15, socket.SOCK_RAW)]:
                number = check(FILTER.seccomp_syscall_resolve_name(b"socket"))
                check(FILTER.seccomp_rule_add_array(ctx, DENY, number, 1, c.byref(rule)))
        check(FILTER.seccomp_load(ctx))
    finally:
        FILTER.seccomp_release(ctx)


# No account or network in the test interpreter. No exec, fork, socket, signals
# to other processes, metadata changes, ptrace or asynchronous kernel I/O.
def lock_test(root):
    for which, limit in [(resource.RLIMIT_AS, 192 << 20), (resource.RLIMIT_CORE, 0),
                         (resource.RLIMIT_CPU, 2), (resource.RLIMIT_FSIZE, 0),
                         (resource.RLIMIT_NOFILE, 32)]:
        resource.setrlimit(which, (limit, limit))
    restrict([(root, READ), (Path(os.__file__).resolve().parent, READ)])
    filter_calls("""read write close lseek pread64 openat newfstatat fstat statx getdents64
        readlink readlinkat getcwd access fcntl ioctl mmap mprotect munmap brk madvise mremap
        rt_sigaction rt_sigprocmask rt_sigreturn sigaltstack getpid gettid getuid geteuid
        getgid getegid clock_gettime clock_nanosleep nanosleep getrandom futex sched_yield
        exit exit_group""", allow_only=True)


PROCESS_DENY = """ptrace process_vm_readv process_vm_writev pidfd_getfd io_uring_setup
    io_uring_enter io_uring_register open_by_handle_at mount unshare setns bpf
    keyctl add_key request_key perf_event_open"""


def offline_account():
    filter_calls(PROCESS_DENY + " socket socketpair connect sendto sendmsg sendmmsg")


def offline_client(folder, binary, port):
    # Only the trusted app-server executable in an empty disposable home. No
    # executable permission on the system tree, scratch, project or shell.
    paths = [(folder, READ | 2 | 16 | 32 | 128 | 256 | 8192 | 16384),
             (binary, EXEC | 4), ("/usr", READ), ("/dev/null", 6)]
    for name in ("/etc/ld.so.cache", "/etc/localtime", "/dev/urandom", "/dev/random",
                 "/proc/self/status", "/proc/self/maps", "/proc/meminfo"):
        if Path(name).exists():
            paths.append((name, 4))
    restrict(paths, port)
    filter_calls(PROCESS_DENY + """ bind listen chmod fchmodat fchmodat2 chown
        fchown fchownat lchown setxattr lsetxattr fsetxattr removexattr lremovexattr
        fremovexattr utime utimes utimensat futimesat""", tcp=True)
