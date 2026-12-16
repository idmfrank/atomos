"""Linux development scratch. Report leftovers without adopting or deleting them."""
import fcntl
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import stat
import tempfile
import time
from contextlib import contextmanager

MAX_JOBS = 64
STALE_AFTER = 24 * 60 * 60
FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW


def location():
    return Path(tempfile.gettempdir()) / f"atomos-dev-scratch-{os.getuid()}"


def check(fd):
    info = os.fstat(fd)
    if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
        raise PermissionError("private scratch directory required")
    return info


@contextmanager
def locked_root(root):
    fd = os.open(root, FLAGS)
    try:
        check(fd)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield fd
    finally:
        os.close(fd)


def entries(fd):
    with os.scandir(fd) as items:
        for count, item in enumerate(items, 1):
            if count > MAX_JOBS:
                raise RuntimeError("review scratch capacity")
            yield item.name


def inventory(root):
    """Advisory classification only. No paths, project content or recursive scan."""
    counts = dict(active=0, leftover=0, stale=0, unknown=0)
    if not os.path.lexists(root):
        return counts
    with locked_root(root) as parent:
        for name in entries(parent):
            if not re.fullmatch(r"job-[a-f0-9]{16}", name):
                counts["unknown"] += 1
                continue
            try:
                job = os.open(name, FLAGS, dir_fd=parent)
                try:
                    info = check(job)
                    fcntl.flock(job, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    age = time.time() - info.st_mtime
                    counts["stale" if age >= STALE_AFTER else "leftover"] += 1
                finally:
                    os.close(job)
            except BlockingIOError:
                counts["active"] += 1
            except OSError:
                counts["unknown"] += 1
    return counts


def has_mount(path):
    # Include bind mounts that can share the parent's device number.
    prefix = os.fsencode(path.resolve())
    with open("/proc/self/mountinfo", "rb") as mounts:
        for line in mounts:
            mount = re.sub(rb"\\([0-7]{3})", lambda m: bytes([int(m[1], 8)]),
                           line.split()[4])
            if mount == prefix or mount.startswith(prefix + b"/"):
                return True
    return False


@contextmanager
def scratch(root=None):
    """Use only for trusted, synchronous development jobs on private local storage."""
    root = location() if root is None else root
    root.mkdir(mode=0o700, exist_ok=True)
    with locked_root(root) as parent:
        if sum(1 for _ in entries(parent)) >= MAX_JOBS:
            raise RuntimeError("review scratch capacity")
        path = root / ("job-" + secrets.token_hex(8))
        os.mkdir(path.name, mode=0o700, dir_fd=parent)
        fd = os.open(path.name, FLAGS, dir_fd=parent)
    try:
        original = check(fd)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            yield path
        finally:
            with locked_root(root) as parent:
                current = os.stat(path.name, dir_fd=parent, follow_symlinks=False)
                if (not os.path.samestat(current, original) or has_mount(path)
                        or not shutil.rmtree.avoids_symlink_attacks):
                    raise RuntimeError("scratch identity changed or cleanup unavailable")
                shutil.rmtree(path.name, dir_fd=parent)
    finally:
        os.close(fd)


if __name__ == "__main__":
    print(json.dumps(inventory(location()), sort_keys=True))
