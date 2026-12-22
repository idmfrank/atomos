"""Trusted host-side tool cache. No repository-provided URLs or install scripts."""

from dataclasses import dataclass
import hashlib
import http.client
import os
from pathlib import Path
import re
import stat
import tempfile
from urllib.parse import urlsplit


@dataclass(frozen=True)
class Tool:
    name: str
    sha256: str
    size: int
    url: str = ""


def validate(tool):
    if (not re.fullmatch("[a-z][a-z0-9-]{0,47}", tool.name)
            or not re.fullmatch("[0-9a-f]{64}", tool.sha256)
            or type(tool.size) is not int or not 0 < tool.size <= 512 * 1024 * 1024):
        raise ValueError("invalid tool pin")


def verify(path, tool):
    validate(tool)
    meta = path.lstat()
    if (not stat.S_ISREG(meta.st_mode) or meta.st_uid not in (0, os.getuid())
            or meta.st_size != tool.size or meta.st_mode & 0o6022 or not os.access(path, os.X_OK)):
        raise ValueError("unsafe installation")
    with path.open("rb") as source:
        if source.read(4) != b"\x7fELF":
            raise ValueError("expected a native executable")
        source.seek(0)
        if hashlib.file_digest(source, "sha256").hexdigest() != tool.sha256:
            raise ValueError("tool checksum mismatch")
    return path


def copy(source, output, size):
    while size:
        chunk = source.read(min(size, 1024 * 1024))
        if not chunk:
            raise ValueError("short tool")
        output.write(chunk)
        size -= len(chunk)
    if source.read(1):
        raise ValueError("oversized tool")


def download(tool, output):
    # This exact URL belongs to the host's trusted release policy. Direct
    # HTTPS, default certificate verification, no redirects, cookies or proxy.
    url = urlsplit(tool.url)
    if (url.scheme != "https" or not url.hostname or url.netloc != url.hostname
            or url.fragment or url.query or not url.path.startswith("/")
            or not re.fullmatch("[A-Za-z0-9./_+-]+", url.path)):
        raise ValueError("invalid tool source")
    connection = http.client.HTTPSConnection(url.hostname, timeout=20)
    try:
        connection.request("GET", url.path, headers={"Accept-Encoding": "identity"})
        with connection.getresponse() as response:
            if (response.status != 200 or response.getheader("Content-Encoding")
                    or response.getheader("Transfer-Encoding")
                    or response.getheader("Content-Length") != str(tool.size)):
                raise ValueError("unexpected tool response")
            copy(response, output, tool.size)
    finally:
        connection.close()


def ensure(cache, tool, *, package=None, offline=True):
    """Return (executable, installed_now). Caller supplies private host policy only."""
    validate(tool)
    if (not cache.is_absolute() or cache.resolve() != cache or not cache.is_dir()
            or cache.stat().st_uid != os.getuid() or cache.stat().st_mode & 0o077):
        raise ValueError("private cache required")
    target = cache / (tool.name + "-" + tool.sha256)
    if os.path.lexists(target):
        return verify(target, tool), False
    if package is None and (offline or not tool.url):
        raise FileNotFoundError("waiting for tool")
    with tempfile.TemporaryDirectory(dir=cache) as folder:
        staged = Path(folder) / tool.name
        with staged.open("xb") as output:
            if package is None:
                download(tool, output)
            else:
                if not stat.S_ISREG(package.lstat().st_mode):
                    raise ValueError("not a regular package")
                with package.open("rb") as source:
                    copy(source, output, tool.size)
            output.flush()
            os.fchmod(output.fileno(), 0o500)
            os.fsync(output.fileno())
        verify(staged, tool)
        try:
            os.link(staged, target)
        except FileExistsError:
            return verify(target, tool), False
        fd = os.open(cache, os.O_DIRECTORY | os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
    return verify(target, tool), True
