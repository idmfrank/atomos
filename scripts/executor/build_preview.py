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


def build(parts, suite, documents, *, expected_html, expected_suite, expected_counts):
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
    return dict(html=html.decode(), suite=suite.decode(), tested_html=expected_html,
                tested_suite=expected_suite, checks=[
                    dict(ordinal=i, document=digest(doc), passed=n)
                    for i, (doc, n) in enumerate(zip(documents, counts), 1)])
