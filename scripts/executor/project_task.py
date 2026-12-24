"""One selected waiting job. The site supplies a trusted catalog channel and maintenance fence."""
import hashlib
import json
import re
import subprocess as sp
import struct
import time

import services as svc


def catalog_channel(binary, catalog, uid, gid, anchor, *, planning=False, application=False):
    """Trusted release paths only. The caller pins the installed binary and catalog."""
    if application and not planning:
        raise ValueError("application needs planning control")
    if (min(uid, gid) <= 0 or not re.fullmatch("[0-9a-f]{32}", anchor)
            or not binary.is_absolute() or binary.resolve(strict=True) != binary
            or binary.stat().st_uid != 0 or binary.stat().st_mode & 0o022
            or not catalog.is_absolute() or catalog.resolve(strict=True) != catalog
            or catalog.stat().st_uid != uid or catalog.stat().st_mode & 0o077):
        raise ValueError("invalid catalog binding")

    def control(frame):
        if frame["kind"] not in ("disclosure", "authorize", "recheck", "settle") and not (
                (planning and frame["kind"] == "next") or (not planning and frame["kind"] == "next_design")):
            raise ValueError("unrecognized action")
        raw = json.dumps(frame, ensure_ascii=False, separators=(",", ":")).encode()
        if len(raw) > 8192:
            raise ValueError("invalid control frame")
        port = "--conversation-control" if application else "--planner-control" if planning else "--commit-control"
        result = sp.run([binary, port, anchor], input=raw, cwd=catalog, env={},
                        user=uid, group=gid, extra_groups=(), umask=0o077,
                        capture_output=True, timeout=10)
        if result.returncode or not 0 < len(result.stdout) <= 8192:
            raise RuntimeError("task unavailable")
        return json.loads(result.stdout)

    return control


def preview(control, project, task):
    if not re.fullmatch("[a-f0-9]{32}", project) or not re.fullmatch("[a-f0-9]{64}", task):
        raise ValueError("invalid task selection")
    scope = control(dict(kind="disclosure", project=project, task=task))
    if (set(scope) != {"project", "task", "serial", "prompt"} or scope["project"] != project
            or scope["task"] != task or type(scope["serial"]) is not int or scope["serial"] < 0
            or not 0 < len(scope["prompt"].encode()) <= 2048):
        raise RuntimeError("invalid disclosure")
    return scope


def dispatch_plan(control, project, invoke):
    """One project, at most one fresh turn. Do not start Codex on an idle poll."""
    if not re.fullmatch("[a-f0-9]{32}", project):
        raise ValueError("invalid project")
    scope = control(dict(kind="next", project=project))
    if scope is None:
        return "idle"
    if (preview(control, project, scope["task"]) != scope
            or not scope["prompt"].startswith("Plan only.")):
        raise RuntimeError("planning selection changed")
    return invoke(scope)


def decision(review):
    svc.show_terms(review)
    print("Project", review["project"], "task", review["task"])
    print("Prior calls", review["prior_calls"], "retained units", review["prior_retained_units"],
          "including unresolved usage. Confirm all included-only checks and uncapped output.")
    prompt = review["body"]["input"][0]["content"]
    planning = prompt.startswith("Plan only.")
    design = prompt.startswith("Design one offline records app.")
    writing = prompt.startswith("Write the requested documents.")
    application = prompt.startswith("Build one small offline command-line application.")
    if application:
        print("One application proposal with source and examples. Local isolated tests and private branch only. No push.")
    elif planning:
        print("One planning turn. Save a private proposal only. No execution or push.")
    elif writing:
        print("One writing turn. The worker may check and commit local documents. No software build or push.")
    elif design:
        print("One app design. The local worker may validate, test and commit a private branch. No push.")
    else:
        print("One project turn. A valid expression can be tested and committed locally. No push.")
    phrase = ("APP " if application else "PLAN " if planning else "WRITE " if writing else "BUILD " if design else "TASK ") + review["decision"][:16]
    return input("Within two minutes type " + phrase + " to send once. Enter declines. ") == phrase


def report_failure(receipt):
    # The owner sees fixed labels only. Never echo provider output or exceptions.
    detail = receipt.get("diagnostic")
    if not isinstance(detail, dict):
        return
    reason = detail.get("reason")
    if reason not in ("event_limit", "stream_limit", "missing_response", "transport", "timeout",
                      "media", "body", "rate_limited", "authorization", "provider_failure", "http",
                      "unsupported", "unavailable", "sdk_stream", "framing", "event_json", "usage",
                      "invalid_stream", "completion", "sequence", "text_conflict", "output", "identity",
                      "policy", "trailing_data", "verifier_rejected", "verifier_unavailable",
                      "verifier_output", "sdk_disagreement", "adapter", "metadata_count",
                      "metadata_position", "metadata_type", "metadata_restricted"):
        reason = "unconfirmed"
    count = detail.get("events_seen")
    print("No verified reply.", reason, "SDK events seen",
          count if type(count) is int and 0 <= count <= 1025 else "unknown", flush=True)


def deny(client):
    # No answer or receipt crosses the pipe. Losing the peer must not disturb settlement.
    try:
        svc.write(client, b'{"state":"denied"}\n')
    except (OSError, ValueError):
        pass


def exchange(child, client, secret, idle, approve, control, scope, *, simulated):
    """Keep the App Server request and the trusted disclosure on separate channels."""
    key = dict(project=scope["project"], task=scope["task"])
    prompt = scope["prompt"]
    try:
        if not idle() or preview(control, **key) != scope:
            raise RuntimeError("selection changed")
        svc.write(client, json.dumps(prompt).encode() + b"\n")
        request = json.loads(svc.line(client, 262144))
        frame = json.dumps(dict(request=request, scope=scope), separators=(",", ":")).encode()
        if not 20 <= len(secret) <= 1024 or len(frame) > 262144:
            raise RuntimeError("invalid frame")
        svc.write(child, struct.pack(">HI", len(secret), len(frame)))
        svc.write(child, secret)
        svc.write(child, frame)
    finally:
        secret[:] = bytes(len(secret))

    claimed = False
    bound = dict(**key, serial=scope["serial"], simulated=simulated)
    try:
        for _ in range(12):
            try:
                event = json.loads(svc.line(child, 32768))
                if not isinstance(event, dict) or not event:
                    raise ValueError
                if "project" in event:
                    result = event["project"]
                    if (not isinstance(result, dict) or "text" not in result
                            or not isinstance(result.get("receipt"), dict)
                            or not {"state", "authorized_requests", "outcome", "usage"} <= result["receipt"].keys()):
                        raise ValueError
            except (RuntimeError, ValueError, OSError, RecursionError):
                deny(client)
                if not claimed:
                    raise RuntimeError("owner response unavailable") from None
                # There is no settlement proof. Never manufacture a successful receipt.
                print("No usable owner response. Usage unknown. Do not retry.", flush=True)
                if not idle() or control(dict(kind="recheck", **bound)) != scope:
                    raise RuntimeError("changed after claim") from None
                claimed = False  # Attempt the final write once, even on a lost acknowledgement.
                return control(dict(kind="settle", **key, simulated=simulated, outcome="unknown"))["state"]
            if event == {"idle": True}:
                current = (control(dict(kind="recheck", **bound)) if claimed
                           else preview(control, **key))
                if current != scope or not idle():
                    raise RuntimeError("task changed")
                svc.write(child, b"\x01")
                continue
            if list(event) == ["review"] and not claimed:
                terms = event["review"]
                svc.validate_terms(terms, prompt=prompt)
                if (terms["policy"] != "codex-project-once-v1"
                        or terms["route"] != "chatgpt_plan" or terms["deadline_ms"] != 30000
                        or terms["response_byte_limit"] != 262144
                        or not re.fullmatch("[0-9a-f]{64}", terms["decision"])
                        or any(terms[k] != scope[k] for k in ("project", "task", "serial"))
                        or not time.time() < terms["expires"] <= time.time() + 121):
                    raise RuntimeError("different disclosure")
                if not approve(terms):
                    child.stdin.close()
                    deny(client)
                    return "declined"
                if not idle() or time.time() >= terms["expires"]:
                    raise RuntimeError("approval expired")
                actual = control(dict(kind="authorize", **bound))
                claimed = True
                if actual != scope:
                    raise RuntimeError("different assignment")
                svc.write(child, terms["decision"].encode("ascii"))
                continue
            if list(event) != ["project"] or not claimed:
                raise RuntimeError("unexpected owner event")
            svc.finish(child)
            result = event["project"]
            receipt, text = result["receipt"], result["text"]
            outcome, usage = receipt["outcome"], receipt["usage"]
            if receipt["state"] != "closed" or receipt["authorized_requests"] != 0:
                raise RuntimeError("unsettled")
            settlement = dict(kind="settle", **key, simulated=simulated, outcome=outcome)
            if outcome == "answered":
                if (not isinstance(text, str) or not 0 < len(text.encode()) <= 4096
                        or not isinstance(usage, dict) or type(usage.get("input")) is not int
                        or type(usage.get("output")) is not int or usage["input"] < 0 or usage["output"] <= 0
                        or usage["input"] + usage["output"] != receipt.get("retained_units")):
                    raise RuntimeError("invalid settlement")
                envelope = dict(state="ready", ledger="settled", text=text, usage=usage)
                svc.write(client, json.dumps(envelope).encode() + b"\n")
                svc.expect(client, hashlib.sha256(text.encode()).hexdigest().encode() + b"\n")
                svc.finish(client)
                settlement.update(text=text, input=usage["input"], output=usage["output"])
            elif outcome not in ("paused", "unknown") or usage is not None or text is not None:
                raise RuntimeError("unknown result")
            else:
                deny(client)
                report_failure(receipt)
            if not idle() or control(dict(kind="recheck", **bound)) != scope:
                raise RuntimeError("changed after settlement")
            claimed = False
            return control(settlement)["state"]
        raise RuntimeError("too many owner events")
    except BaseException:
        if claimed:
            # Even a crash before settlement cannot put this job back on the queue.
            control(dict(kind="settle", **key, simulated=simulated, outcome="unknown"))
        raise
