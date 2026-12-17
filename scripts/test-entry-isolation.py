"""Unprivileged, disposable service rehearsal. Never install or address a live unit."""
import argparse
import http.client
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import sqlite3
import ssl
import subprocess
import tempfile
import time
from contextlib import closing

HOST = "entry.example.invalid"
PROCEDURE = dict(name="check_sample_report", version=1, report="sample_report")
RESULT = dict(id=1, dispatches=1, model_calls=0, route="local", state="completed",
              procedure=PROCEDURE, report=dict(status="Failed",
              evidence="Expected 12 records, received 9."))


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(*args, cwd=None, payload=b"", required=True, limit=8):
    proc = subprocess.run(args, cwd=cwd, input=payload, capture_output=True, timeout=limit)
    if proc.returncode:
        check(not required, f"{Path(args[0]).name} exited {proc.returncode}")
        return None
    return proc.stdout


def wait_for(probe, label):
    end = time.monotonic() + 7
    while time.monotonic() < end:
        result = probe()
        if result:
            return result
        time.sleep(0.05)
    raise RuntimeError(f"timeout waiting for {label}")


def owner_sessions():
    rows = json.loads(run("loginctl", "list-sessions", "--no-legend", "--no-pager",
                          "--json=short"))
    return [row for row in rows if int(row["uid"]) == os.getuid()
            and row["class"] not in ("manager", "manager-early")]


def build():
    common = ("--offline", "--locked", "--message-format=json")
    worker = run("cargo", "build", *common, "-p", "atomos-tools", "--bin", "atomos-tools",
                 "-p", "atomos-tasks", "--features", "local-tools", "--bin", "atomos-workspace",
                 limit=240)
    entry = run("cargo", "test", *common, "-p", "atomos-entry", "--lib", "--no-run", limit=240)
    artifacts = {}
    for line in (worker + entry).splitlines():
        obj = json.loads(line)
        if obj.get("executable"):
            artifacts[obj["target"]["name"]] = Path(obj["executable"])
    return artifacts


class Trial:
    def __init__(self, base, artifacts):
        self.base = base
        self.work = base / "sample"
        self.peer = base / "browser"
        self.cli = base / "atomos-workspace"
        self.units = set()
        self.work.mkdir(mode=0o700)
        self.peer.mkdir(mode=0o700)
        check(len(os.fsencode(self.work / "worker.sock")) < 108, "choose a shorter TMPDIR")
        for name in ("atomos-workspace", "atomos-tools", "atomos_entry"):
            shutil.copyfile(artifacts[name], base / name)
            (base / name).chmod(0o700)
        run(self.cli, "--init-sample", cwd=self.work)

    def start(self, mode):
        unit = f"atomos-trial-{secrets.token_hex(12)}.service"
        worker = mode == "worker"
        directory = self.work if worker else self.peer
        command = [self.cli, "--serve"] if worker else [
            f"ATOMOS_TEST_ENTRY={mode}", self.base / "atomos_entry",
            "--ignored", "--exact", "tests::isolation_peer"]
        families = "AF_UNIX" if worker else "AF_UNIX AF_INET"
        self.units.add(unit)
        run("systemd-run", "--user", "--quiet", "--collect", "--unit", unit,
            "--working-directory", directory, "--service-type=exec",
            "-p", "Restart=on-failure", "-p", "RestartSec=200ms",
            "-p", "StartLimitIntervalSec=120", "-p", "StartLimitBurst=2",
            "-p", "RuntimeMaxSec=45", "-p", "TimeoutStopSec=3",
            "-p", "NoNewPrivileges=yes", "-p", "UMask=0077",
            "-p", f"RestrictAddressFamilies={families}", "-p", "LimitCORE=0",
            "-p", "StandardOutput=null", "-p", "StandardError=null",
            "/usr/bin/env", "-i", "PATH=/usr/bin:/bin", *command)
        return unit

    def stop(self, unit):
        check(unit in self.units, "unowned unit")
        run("systemctl", "--user", "stop", unit, required=False)
        wait_for(lambda: run("systemctl", "--user", "show", unit, "-p", "LoadState",
                             "--value").strip() == b"not-found", "unit collection")
        self.units.remove(unit)

    def pid(self, unit):
        check(unit in self.units, "unowned unit")
        return int(run("systemctl", "--user", "show", unit, "-p", "MainPID", "--value"))

    def crash(self, unit):
        old = self.pid(unit)
        check(old > 0, "unit not running")
        run("systemctl", "--user", "kill", "--kill-whom=main", "--signal=KILL", unit)
        wait_for(lambda: self.pid(unit) not in (0, old), "automatic restart")
        check(run("systemctl", "--user", "show", unit, "-p", "NRestarts",
                  "--value").strip() == b"1", "unexpected restart count")

    def scope(self):
        raw = wait_for(lambda: run(self.cli, "--scope", cwd=self.work, required=False),
                       "worker readiness")
        return json.loads(raw)["scope"]

    def request(self, op, **fields):
        frame = json.dumps(dict(op=op, scope=self.binding, **fields)).encode()
        return json.loads(run(self.cli, "--request", cwd=self.work, payload=frame))

    def connect(self, unit):
        pid = self.pid(unit)

        def info():
            try:
                line, cert = (self.peer / "peer").read_bytes().split(b"\n", 1)
            except FileNotFoundError:
                return None
            generation, port = map(int, line.split())
            return (port, cert) if generation == pid else None

        self.port, cert = wait_for(info, "entry instance")
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        self.tls.load_verify_locations(cadata=cert)
        check(self.http("GET", "/ready")[:2] == (200, "ready\n"), "entry readiness")

    def http(self, method, path, cookie="", csrf="", body=b""):
        headers = {"Host": HOST, "Origin": f"https://{HOST}", "X-AtomOS-Project": "alpha"}
        if body:
            headers.update({"Content-Type": "application/octet-stream",
                            "Content-Length": str(len(body)), "X-AtomOS-User": "fixture"})
        if cookie:
            headers["Cookie"] = cookie
        if csrf:
            headers["X-AtomOS-CSRF"] = csrf
        fields = "".join(f"{k}: {v}\r\n" for k, v in headers.items())
        with socket.create_connection(("127.0.0.1", self.port), timeout=3) as raw:
            with self.tls.wrap_socket(raw, server_hostname=HOST) as stream:
                stream.sendall(f"{method} {path} HTTP/1.1\r\n{fields}\r\n".encode() + body)
                with http.client.HTTPResponse(stream) as reply:
                    reply.begin()
                    return (reply.status, reply.read(512).decode(),
                            reply.getheader("Set-Cookie", "").split(";")[0])

    def login(self):
        code, csrf, cookie = self.http("POST", "/login", body=b"sample secret")
        check(code == 200 and len(csrf) == 64 and cookie.startswith("__Host-atomos="),
              "synthetic login failed")
        return cookie, csrf

    def revoked(self, cookie):
        check(self.http("GET", "/session", cookie) == (403, "", ""), "session persisted")

    def schedule(self):
        check(self.request("schedule_status") == {"state": "off"}, "unexpected prior work")
        plan = dict(generation=1, procedure=PROCEDURE, first_at=int(time.time()) + 4,
                    interval_seconds=60, runs=1)
        state = self.request("schedule", schedule=plan)
        check(state["state"] == "active" and state["accepted"] == 0, "schedule not pending")
        return plan["first_at"]

    def receipt(self):
        # Observe completion independently, before reconnecting any workspace client.
        uri = (self.work / "tasks/tasks.db").as_uri() + "?mode=ro"
        with closing(sqlite3.connect(uri, uri=True, timeout=1)) as db:
            db.execute("BEGIN")
            tasks = db.execute("SELECT id, submission_key, state, dispatches FROM task").fetchall()
            if not tasks or tasks[0][2] in ("queued", "running"):
                return None
            check(tasks == [(1, "scheduled:1:1", "completed", 1)], "task changed or repeated")
            # The actor closes the schedule on a later tick than the task.
            series = db.execute("SELECT generation, accepted, last_task, state "
                                "FROM report_schedule").fetchall()
            if series == [(1, 1, 1, "active")]:
                return None
            check(series == [(1, 1, 1, "completed")], "schedule not reconciled")
            receipts = db.execute("SELECT * FROM local_receipt").fetchall()
            check(len(receipts) == 1, "expected one receipt")
            return receipts

    def recover(self, receipt):
        check(self.scope() == self.binding, "workspace identity changed")
        status = self.request("schedule_status")
        check(status["state"] == "completed" and status["accepted"] == status["last_task"] == 1,
              "schedule changed")
        result = self.request("scheduled_result", generation=1, occurrence=1)
        check(result == RESULT and self.receipt() == receipt, "saved result changed")

    def exercise(self, observe_logout):
        worker = self.start("worker")
        self.binding = self.scope()
        worker_pid = self.pid(worker)
        entry = self.start("sessions")
        self.connect(entry)
        cookie, csrf = self.login()
        if observe_logout:
            check(owner_sessions(), "expected an initial OS login")
        due = self.schedule()
        check(self.http("POST", "/logout", cookie, csrf)[0] == 200, "logout failed")
        self.revoked(cookie)
        self.stop(entry)
        check(time.time() < due, "entry was still present when work became due")
        if observe_logout:
            print("Disconnect test login now", flush=True)
            wait_for(lambda: not owner_sessions(), "last OS logout")
            check(time.time() < due and self.receipt() is None, "logout too late")
        receipt = wait_for(self.receipt, "unattended completion")
        if observe_logout:
            check(not owner_sessions(), "OS login present at completion")
            print("PASS no owner login at pre-due and completion checks", flush=True)
        check(self.pid(worker) == worker_pid, "entry stop disturbed worker")
        self.recover(receipt)

        entry = self.start("sessions")
        self.connect(entry)
        self.revoked(cookie)
        cookie, _ = self.login()
        self.crash(entry)
        self.connect(entry)
        self.revoked(cookie)
        check(self.pid(worker) == worker_pid, "entry crash disturbed worker")
        self.recover(receipt)

        cookie, csrf = self.login()
        entry_pid = self.pid(entry)
        self.crash(worker)
        self.recover(receipt)
        check(self.pid(entry) == entry_pid and
              self.http("GET", "/session", cookie)[:2] == (200, csrf),
              "worker restart disturbed session")

        # Roll back intake only. Preserve all writes at the original store root.
        worker_pid = self.pid(worker)
        self.stop(entry)
        fallback = self.start("ready")
        self.connect(fallback)
        try:
            self.http("GET", "/session", cookie)
        except (http.client.RemoteDisconnected, ConnectionResetError, ssl.SSLEOFError):
            pass
        else:
            raise RuntimeError("session route still enabled")
        check(self.http("GET", "/ready")[0] == 200, "fallback unhealthy")
        self.stop(fallback)
        check(self.pid(worker) == worker_pid, "rollback disturbed worker")
        self.recover(receipt)


def main():
    check(os.getuid() != 0, "run as an unprivileged user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--observe-logout", action="store_true",
                        help="require an independently supervised run and last OS logout")
    args = parser.parse_args()
    os.umask(0o077)
    artifacts = build()
    base = Path(tempfile.mkdtemp(prefix="entry-")).resolve()
    trial = None
    try:
        trial = Trial(base, artifacts)
        trial.exercise(args.observe_logout)
    finally:
        if trial:
            for unit in list(trial.units):
                trial.stop(unit)
        shutil.rmtree(base)
    print("PASS isolated logout, unattended check, independent restarts and intake rollback")


if __name__ == "__main__":
    main()
