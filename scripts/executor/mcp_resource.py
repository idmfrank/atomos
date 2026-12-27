"""One stateless OAuth-protected discovery request on an accepted Unix socket."""
import base64
import hashlib
from http import HTTPStatus
import json
import os
from pathlib import Path
import re
import socket
import stat
import struct
import subprocess
import sys
import time

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import rsa
import jwt

SCOPE = "projects:read"
META = "/.well-known/oauth-protected-resource"
VERSIONS = ("2025-11-25", "2025-06-18", "2025-03-26")
LIMIT = 16384
DNS = r"https://(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}"
REQUIRED = ("exp", "iat", "sub", "aud", "iss", "jti", "client_id", "scope")
FIELDS = {"issuer", "resource", "subject", "client_id", "kid", "public_key", "valid_from", "revoked"}


def requested_scopes(policy):
    # OAuth clients use the challenge first and discovery metadata as fallback.
    # The issuer owns renewal. The resource still accepts access tokens only.
    grant = policy.get("grant")
    if grant and grant["renewable"] and policy["valid_from"] <= time.time() < grant["expires_at"]:
        return [SCOPE, "offline_access"]
    return [SCOPE]


def bearer_challenge(scopes):
    scope = " ".join(scopes)
    return f'Bearer resource_metadata="http://localhost{META}/mcp", scope="{scope}"'


def require(condition):
    if not condition:
        raise ValueError("invalid")


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def parse(raw):
    value = json.loads(raw.decode("utf-8"), object_pairs_hook=unique,
                       parse_constant=lambda _: require(False))
    require(type(value) is dict)
    return value


def text(value):
    return type(value) is str and re.fullmatch(r"[!-~]{1,256}", value)


def selection_pin(p):
    # The local reader computes the same digest from its own selection file.
    # A sample and a selected reader deliberately use different wire formats.
    if "grant" not in p:
        return None
    g = p["grant"]
    require(type(g) is dict and set(g) == {"anchor", "selection", "renewable", "expires_at"})
    entries = g["selection"]
    require(type(g["renewable"]) is bool and type(g["expires_at"]) is int
            and p["valid_from"] < g["expires_at"] < 2**63
            and text(g["anchor"]) and re.fullmatch("[a-f0-9]{32}", g["anchor"])
            and (entries in ("active_and_new", "active_with_progress") or (type(entries) is list and 1 <= len(entries) <= 8)))
    if entries in ("active_and_new", "active_with_progress"):
        mode = "progress" if entries == "active_with_progress" else "active"
        raw = f"discovery-{mode}-v1\n{g['anchor']}\n{g['expires_at']}"
        return mode + ":" + hashlib.sha256(raw.encode("ascii")).hexdigest()
    ids = set()
    for entry in entries:
        require(text(entry) and re.fullmatch(r"[a-f0-9]{32}@(0|[1-9][0-9]{0,18})", entry))
        project, revision = entry.split("@")
        require(project not in ids and int(revision) < 2**63 and int(revision) % 2 == 0)
        ids.add(project)
    return hashlib.sha256("\n".join(["discovery-v1", g["anchor"], str(g["expires_at"]), *entries]).encode("ascii")).hexdigest()


def policy(path):
    # Open anew on each request. Use a trusted directory and atomic replacement.
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as file:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and
                info.st_uid in (0, os.geteuid()) and stat.S_IMODE(info.st_mode) in (0o400, 0o440, 0o600, 0o640) and
                0 < info.st_size <= LIMIT)
        raw = file.read(LIMIT + 1)
        require(len(raw) == info.st_size)
    p = parse(raw)
    require(set(p) in (FIELDS, FIELDS | {"grant"}) and re.fullmatch(DNS + r"/mcp", p["resource"]) and
            re.fullmatch(DNS + r"(?:/[A-Za-z0-9_-]+)*/?", p["issuer"]) and
            all(text(p[k]) for k in ("kid", "client_id", "subject")) and
            type(p["valid_from"]) is int and p["valid_from"] > 0 and
            type(p["revoked"]) is list and len(p["revoked"]) <= 128 and
            all(text(v) for v in p["revoked"]))
    key = serialization.load_pem_public_key(p["public_key"].encode("ascii"))
    require(isinstance(key, rsa.RSAPublicKey) and 2048 <= key.key_size <= 4096)
    return p, key, selection_pin(p)


def verify(auth, p, key):
    require(len(auth) <= 8192 and re.fullmatch(r"(?i:Bearer) [\w-]+\.[\w-]+\.[\w-]+", auth, re.ASCII))
    token = auth[7:]
    header, body, _ = token.split(".")
    # Reject ambiguous JSON and key selectors. Only the configured key is used.
    h = parse(base64.urlsafe_b64decode(header + "==="))
    require(set(h) == {"kid", "alg", "typ"} and h["kid"] == p["kid"] and
            h["alg"] == "RS256" and h["typ"] in ("at+jwt", "application/at+jwt"))
    parse(base64.urlsafe_b64decode(body + "==="))
    c = jwt.decode(token, key, algorithms=["RS256"], audience=p["resource"],
                   issuer=p["issuer"], options={"require": list(REQUIRED), "strict_aud": True})
    require(c["iss"] == p["issuer"] and c["aud"] == p["resource"] and
            c["sub"] == p["subject"] and c["client_id"] == p["client_id"] and
            text(c["jti"]) and c["jti"] not in p["revoked"] and
            all(type(c[k]) is int for k in ("exp", "iat", "nbf") if k in c) and
            p["valid_from"] <= c["iat"] <= time.time() < c["exp"] <= c["iat"] + 900)
    # A refresh grant never extends local authority. Some issuers omit the
    # offline marker on replacement access tokens. It is never a tool scope.
    scope = c["scope"]
    if "grant" in p:
        grant = p["grant"]
        require(time.time() < grant["expires_at"])
        if grant["renewable"] and scope in (SCOPE + " offline_access", "offline_access " + SCOPE):
            return True
    return scope == SCOPE


def wire(value):
    return json.dumps(value, separators=(",", ":"), allow_nan=False).encode()


def dispatch(msg, binary, reader, listener, version, pin, scopes):
    # Give each HTTP exchange an independent stdio session. No bearer, client
    # metadata, session state or caller-controlled command reaches the child.
    require(msg.get("jsonrpc") == "2.0" and set(msg) <= {"jsonrpc", "id", "method", "params"})
    method = msg["method"]
    params = msg.get("params", {})
    require(type(params) is dict and type(params.get("_meta", {})) is dict)
    if "id" not in msg:
        require(method == "notifications/initialized" and set(params) <= {"_meta"})
        return None
    ident = msg["id"]
    require((type(ident) is int and abs(ident) < 2**53) or
            (type(ident) is str and len(ident.encode()) <= 256))
    if method not in ("initialize", "tools/list", "tools/call", "ping"):
        return dict(jsonrpc="2.0", id=ident, error=dict(code=-32601, message="Method not found"))
    tools_allowed = ["health", "list_projects"]
    if pin and pin.startswith("progress:"):
        tools_allowed.append("get_project_status")
    if method == "tools/call":
        name, args = params.get("name"), params.get("arguments", {})
        valid = name in tools_allowed and not set(params) - {"name", "arguments", "_meta"}
        if name == "get_project_status":
            valid = (valid and type(args) is dict and set(args) <= {"project_id", "cursor"}
                     and text(args.get("project_id")) and re.fullmatch("[0-9a-f]{32}", args["project_id"])
                     and ("cursor" not in args or (text(args["cursor"]) and
                          re.fullmatch("[1-9][0-9]{0,2}:[0-9a-f]{64}", args["cursor"]))))
        else:
            valid = valid and args == {}
        if not valid:
            return dict(jsonrpc="2.0", id=ident, error=dict(code=-32602, message="Invalid parameters"))
        params = {"name": name, "arguments": args}
    elif method == "initialize":
        require(isinstance(params.get("protocolVersion"), str) and
                type(params.get("clientInfo")) is dict and type(params.get("capabilities")) is dict)
        version = params["protocolVersion"] if params["protocolVersion"] in VERSIONS else VERSIONS[0]
    else:
        require(set(params) <= {"_meta"})
        params = {}
    frames = [dict(jsonrpc="2.0", id=1, method="initialize",
                   params=dict(protocolVersion=version, clientInfo=dict(name="resource", version="1"),
                               capabilities={}))]
    if method != "initialize":
        frames.extend([dict(jsonrpc="2.0", method="notifications/initialized"),
                       dict(jsonrpc="2.0", id=2, method=method, params=params)])
    command = [binary, reader, listener] + ([pin] if pin else [])
    proc = subprocess.run(command, env={}, cwd="/", timeout=7,
                          input=b"".join(wire(v) + b"\n" for v in frames),
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True)
    lines = proc.stdout.splitlines()
    require(len(lines) == (1 if method == "initialize" else 2))
    reply = parse(lines[-1])
    require(reply["id"] == len(lines) and reply["jsonrpc"] == "2.0")
    reply["id"] = ident
    if method == "tools/list":
        tools = reply["result"]["tools"]
        require([t["name"] for t in tools] == tools_allowed)
        for tool in tools:
            require(tool["annotations"]["readOnlyHint"] is True)
            auth = [{"type": "oauth2", "scopes": scopes}]
            tool["securitySchemes"] = auth
            tool["_meta"] = {"securitySchemes": auth}
    return reply


def respond(conn, code, data=None, challenge=None):
    body = wire(data) if data is not None else b""
    headers = [f"HTTP/1.1 {code} {HTTPStatus(code).phrase}", "Cache-Control: no-store",
               "Connection: close", f"Content-Length: {len(body)}"]
    if body:
        headers.append("Content-Type: application/json")
    if challenge:
        headers.append("WWW-Authenticate: " + challenge)
    if code == 405:
        headers.append("Allow: POST")
    conn.sendall(("\r\n".join(headers) + "\r\n\r\n").encode() + body)


def receive(conn):
    # One bounded HTTP/1.1 message. Never reuse or forward the HTTP connection.
    raw = bytearray()
    while b"\r\n\r\n" not in raw:
        chunk = conn.recv(4096)
        require(chunk and len(raw) + len(chunk) <= LIMIT + 4096)
        raw.extend(chunk)
    head, body = bytes(raw).split(b"\r\n\r\n", 1)
    require(len(head) <= LIMIT)
    first, *rest = head.decode("ascii").split("\r\n")
    method, path, http = first.split(" ")
    require(http == "HTTP/1.1" and len(rest) <= 64)
    headers = {}
    for line in rest:
        name, value = line.split(":", 1)
        name = name.lower()
        require(re.fullmatch("[a-z0-9_-]+", name) and name not in headers and
                re.fullmatch("[ -~]*", value))
        headers[name] = value.strip()
    require(headers["host"] == "localhost" and
            not headers.keys() & {"transfer-encoding", "content-encoding", "expect", "upgrade"})
    length = headers.get("content-length", "0")
    require(re.fullmatch("[0-9]{1,5}", length) and len(body) <= int(length) <= LIMIT)
    while len(body) < int(length):
        chunk = conn.recv(int(length) - len(body))
        require(chunk)
        body += chunk
    return method, path, headers, body


def serve(conn, peer, config, binary, reader, listener):
    _, uid, _ = struct.unpack("3i", conn.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
    if not peer or uid != peer:
        return
    conn.settimeout(3)
    try:
        method, path, headers, body = receive(conn)
    except (ValueError, KeyError):
        return respond(conn, 400)
    if "origin" in headers and headers["origin"] != "https://chatgpt.com":
        return respond(conn, 403)
    p, key, pin = policy(config)
    scopes = requested_scopes(p)
    prompt = bearer_challenge(scopes)
    if path in (META, META + "/mcp") and method == "GET" and not body:
        return respond(conn, 200, dict(resource=p["resource"], authorization_servers=[p["issuer"]],
                                       scopes_supported=scopes, bearer_methods_supported=["header"]))
    if path != "/mcp":
        return respond(conn, 404)
    auth = headers.get("authorization", "")
    if not auth:
        return respond(conn, 401, challenge=prompt)
    try:
        allowed = verify(auth, p, key)
    except (jwt.PyJWTError, ValueError, TypeError, OverflowError, RecursionError, KeyError):
        return respond(conn, 401, challenge=prompt + ', error="invalid_token"')
    if not allowed:
        return respond(conn, 403, challenge=prompt + ', error="insufficient_scope"')
    if method != "POST":
        return respond(conn, 405)
    if headers.get("content-type", "").split(";")[0].strip().lower() != "application/json":
        return respond(conn, 415)
    version = headers.get("mcp-protocol-version", "2025-03-26")
    if version not in VERSIONS:
        return respond(conn, 400)
    try:
        msg = parse(body)
        reply = dispatch(msg, binary, reader, listener, version, pin, scopes)
    except (ValueError, TypeError, KeyError, RecursionError, OverflowError):
        return respond(conn, 400)
    # Suppress even an in-flight result after revocation, rotation or expiry.
    if policy(config)[0] != p or not verify(auth, p, key):
        return respond(conn, 401, challenge=bearer_challenge([SCOPE]) + ', error="invalid_token"')
    respond(conn, 202 if reply is None else 200, reply)


def main():
    peer, config, binary, reader, listener = sys.argv[1:]
    require(sys.flags.isolated and os.getuid() == os.geteuid() != 0 and
            all(Path(s).is_absolute() for s in (config, binary, reader)))
    with socket.socket(fileno=0) as conn:
        require(conn.family == socket.AF_UNIX and conn.type == socket.SOCK_STREAM)
        try:
            serve(conn, int(peer), config, binary, reader, listener)
        except Exception:
            respond(conn, 503)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        sys.exit(1)
