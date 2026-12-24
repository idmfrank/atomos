"""Build operator-reviewed sources under an offline service, never checkout code."""
from hashlib import sha256
import errno
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile


def digest(raw):
    return sha256(raw).hexdigest()


def checked_picture(raw, expected):
    """Accept a reviewed, non-interlaced RGB(A) PNG with no metadata chunks."""
    import zlib
    if (not raw or len(raw) > 24576 or digest(raw) != expected
            or not raw.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
            or len(raw) < 57):
        raise ValueError("unreviewed screenshot")
    number = lambda b: int.from_bytes(b, "big")
    width, height = number(raw[16:20]), number(raw[20:24])
    if (not 1 <= width <= 2048 or not 1 <= height <= 2048
            or raw[24:29] not in (b"\x08\x02\0\0\0", b"\x08\x06\0\0\0")):
        raise ValueError("image format")
    compressed = bytearray()
    pos = 8
    while pos + 12 <= len(raw):
        end = pos + 8 + number(raw[pos:pos+4])
        tag = raw[pos+4:pos+8]
        if end + 4 > len(raw) or zlib.crc32(raw[pos+4:end]) != number(raw[end:end+4]):
            raise ValueError("image checksum")
        if pos != 8:
            if tag == b"IEND" and end == pos+8 and end+4 == len(raw):
                break
            if tag != b"IDAT":
                raise ValueError("image metadata")
            compressed.extend(raw[pos+8:end])
        pos = end + 4
    else:
        raise ValueError("truncated image")
    stride = 1 + width * (3 if raw[25] == 2 else 4)
    z = zlib.decompressobj()
    try:
        rows = z.decompress(compressed, height*stride + 1)
    except zlib.error as exc:
        raise ValueError("image data") from exc
    if (not z.eof or z.unused_data or len(rows) != height*stride
            or any(f > 4 for f in rows[::stride])):
        raise ValueError("image rows")
    return dict(png_hex=raw.hex(), sha256=expected)


def build(parts, suite, documents, *, expected_html, expected_suite, expected_counts,
          screenshot=None, expected_screenshot=None):
    """Return catalog fields only after the pinned build passes the reviewed suite.

    The caller is the trusted local operator. Neither pins nor executable inputs
    may come from a web request, a project checkout or a provider reply.
    """
    if os.geteuid() == 0:
        raise ValueError("requires a non-root user")
    # Some user service managers accept a namespace request but retain the
    # host network. Require actual denial before handling executable inputs.
    for family in (socket.AF_INET, socket.AF_INET6):
        try:
            probe = socket.socket(family)
        except OSError as error:
            if error.errno not in (errno.EAFNOSUPPORT, errno.EPERM, errno.EACCES):
                raise
        else:
            probe.close()
            raise ValueError("Internet sockets must be denied")
    if not (1 <= len(parts) <= 16 and sum(map(len, parts)) <= 65536
            and 0 < len(suite) <= 16384 and 1 <= len(documents) <= 5
            and all(0 < len(doc) <= 4096 for doc in documents)
            and len(expected_counts) == len(documents)
            and all(type(n) is int and 1 <= n <= 128 for n in expected_counts)):
        raise ValueError("invalid build limits")
    html = b"".join(parts)
    if digest(html) != expected_html or digest(suite) != expected_suite:
        raise ValueError("unreviewed build")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "brief").mkdir(mode=0o700)
        (root / "index.html").write_bytes(html)
        (root / "tests.cjs").write_bytes(suite)
        for n, doc in enumerate(documents, 1):
            (root / "brief" / f"task-{n}.md").write_bytes(doc)
        # Run only reviewed code. Node permissions alone do not isolate hostile code.
        with tempfile.TemporaryFile() as log:
            subprocess.run(["/usr/bin/node", "--permission", "--allow-fs-read="+tmp,
                            "--max-old-space-size=64", "tests.cjs"],
                           env={}, cwd=root, stdin=subprocess.DEVNULL, stdout=log,
                           stderr=subprocess.DEVNULL, timeout=15, check=True)
            log.seek(0)
            output = log.read(8193)
        if not output.strip() or len(output) > 8192:
            raise ValueError("invalid test report")
        counts = json.loads(output.splitlines()[-1])
        if counts != expected_counts or any(type(n) is not int for n in counts):
            raise ValueError("incomplete tests")
    result = dict(html=html.decode(), suite=suite.decode(), tested_html=expected_html,
                tested_suite=expected_suite, checks=[
                    dict(ordinal=i, document=digest(doc), passed=n)
                    for i, (doc, n) in enumerate(zip(documents, counts), 1)])
    if screenshot is not None or expected_screenshot is not None:
        result["screenshot"] = checked_picture(screenshot, expected_screenshot)
    return result
