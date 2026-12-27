#!/usr/bin/env python3
"""Independent row-032-1057/1055 probe.

Every verdict snapshot is read before the plain runner is invoked.  The probe
records raw hook output and the read-only store snapshots for every row.  It is
intended for the GitHub-hosted free runners only.
"""
import json
import os
import re
import sqlite3
import subprocess as sp
import time
import traceback
from pathlib import Path
from project import Project, command

W = Path(os.environ["GITHUB_WORKSPACE"])
OUT = W / "evidence"
OUT.mkdir(exist_ok=True)
RUNNER = os.environ.get("PROBE_RUNNER", "node")
VERSION = os.environ.get("PROBE_VERSION", "head")
MODE = os.environ.get("PROBE_MODE", "pilot")
SHARD = int(os.environ.get("PROBE_SHARD", "0"))
ROUNDS = 2 if MODE == "pilot" else 30


def write_row(row):
    with (OUT / "rows.jsonl").open("a") as f:
        f.write(json.dumps(row, sort_keys=True) + "\n")
    print(json.dumps({k: row.get(k) for k in ("case", "version", "runner", "round", "bad", "error")}), flush=True)


def text(raw):
    """Return all human-facing hook text from Claude's JSON response."""
    if not raw["out"].strip():
        return raw["err"]
    try:
        value = json.loads(raw["out"])
    except json.JSONDecodeError:
        return raw["out"] + raw["err"]
    parts = []
    def walk(v):
        if isinstance(v, str):
            parts.append(v)
        elif isinstance(v, list):
            for x in v: walk(x)
        elif isinstance(v, dict):
            for k, x in v.items():
                if k in {"additionalContext", "reason", "systemMessage", "hookSpecificOutput"}:
                    walk(x)
    walk(value)
    return "\n".join(parts) + ("\n" + raw["err"] if raw["err"] else "")


def paths_in_message(s):
    if "FAIL" not in s and "PASS" not in s:
        return []
    return sorted(set(re.findall(r"tests/test_\d{3}(?:\.test\.mjs|\.py)", s)))


def snapshot(p):
    """Read the store using mode=ro and one explicit read transaction."""
    db = p.root / ".git/squeal/store.sqlite"
    if not db.exists():
        return {"at": time.time_ns() // 1_000_000, "known": [], "keys": [], "runs": [], "views": []}
    with sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=3) as c:
        c.row_factory = sqlite3.Row
        c.execute("BEGIN")
        q = lambda sql: [dict(r) for r in c.execute(sql)]
        return {
            "at": time.time_ns() // 1_000_000,
            "known": q("SELECT c.test_path AS path,k.outcome,k.validity,k.observed_at,k.fingerprint FROM known_states k JOIN checks c ON c.id=k.check_id WHERE c.kind='test' ORDER BY c.test_path"),
            "keys": q("SELECT path,key,revision,pending FROM test_file_keys ORDER BY path"),
            "runs": q("SELECT id,started_at,ended_at,end_state FROM runs ORDER BY rowid"),
            "views": q("SELECT v.session_id,c.test_path AS path,v.outcome,v.fingerprint,v.told_at FROM consumer_views v JOIN checks c ON c.id=v.check_id WHERE c.kind='test' ORDER BY v.session_id,c.test_path"),
        }


def current(p):
    s = snapshot(p)
    return {r["path"]: r for r in s["known"] if r["validity"] == "current"}


def wait_settled(p, timeout=90):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        s = snapshot(p)
        if (len([r for r in s["known"] if r["validity"] == "current"]) >= len(p.names)
                and not any(r["pending"] is not None for r in s["keys"])
                and not any(r["ended_at"] is None for r in s["runs"])):
            return s
        time.sleep(.05)
    raise RuntimeError("validation did not settle")


class Probe(Project):
    def __init__(self, version, label):
        super().__init__(version, label, 30)
        self.sessions = {x: f"{label}-{x}" for x in ("A", "B")}
        # Three known failures; file 3 is the beside-run edit.
        for n in (0, 1, 2):
            self.source(n, 0)
        self.cmd(["git", "add", "-A"])
        self.cmd(["git", "commit", "-qm", "initial failures"])
        cfg = json.loads((self.root / "squeal.config.json").read_text())
        cfg["baseline"]["onStart"] = "lookup-then-run-missing"
        self.put("squeal.config.json", json.dumps(cfg))

    def hook(self, who, event, edits=()):
        entry = {
            "SessionStart": "session-start",
            "PostToolBatch": "post-tool-batch",
            "UserPromptSubmit": "user-prompt-submit",
            "Stop": "stop",
        }[event]
        payload = {
            "session_id": self.sessions[who],
            "cwd": str(self.root),
            "hook_event_name": event,
            "tool_calls": [{"tool_name": "Edit", "tool_input": {"file_path": str(self.root / self.path(n))}} for n in edits],
        }
        if event == "SessionStart": payload["source"] = "startup"
        if event == "Stop": payload["stop_hook_active"] = False
        raw = self.cli("hook", "claude-code", entry, input=json.dumps(payload), timeout=15)
        return {"event": event, "who": who, "raw": raw, "text": text(raw)}


def calls_between(p, row, duration, stop=False):
    end = time.monotonic() + duration
    stop_done = False
    while time.monotonic() < end:
        for who in ("A", "B"):
            for event in ("PostToolBatch", "UserPromptSubmit"):
                before = snapshot(p)
                item = p.hook(who, event)
                after = snapshot(p)
                row["hooks"].append({"who": who, "before": before, "after": after, **item})
                if item["raw"]["seconds"] > 1.8:
                    row["bad"].append(f"hook over 1.8s: {who}/{event} {item['raw']['seconds']}")
        if stop and not stop_done:
            before = snapshot(p)
            item = p.hook("A", "Stop")
            after = snapshot(p)
            row["hooks"].append({"who": "A", "before": before, "after": after, **item})
            stop_done = True
        time.sleep(.3)


def failure_delivery(row, p, expected):
    """Check every new failure is heard, once, and Stop never silently passes it."""
    occurrences = {}
    edits = row["edits"]
    for i, h in enumerate(row["hooks"]):
        # An edited file belongs to the newest saved edit epoch at this hook.
        for path in paths_in_message(h["text"]):
            n = int(re.search(r"test_(\d+)", path).group(1))
            epoch = sum(path in e["paths"] and e["at"] <= h["raw"]["begin"] for e in edits)
            occurrences.setdefault((h["who"], path, epoch), []).append(i)
            if "PASS" in h["text"] and expected.get(path) == "fail":
                row["bad"].append(f"pass message while plain runner fails: {h['who']} {path}")
        if h["event"] == "Stop":
            before_fail = [x["path"] for x in h["before"]["known"] if x["validity"] == "current" and x["outcome"] == "fail"]
            if before_fail and not h["text"].strip():
                row["bad"].append(f"silent Stop with current failures: {before_fail}")
            # A stop is the final hook in this probe; all currently untold
            # failures must occur in this or the immediately preceding hook.
            for path in before_fail:
                if not any(k[1] == path and any(j <= i for j in js) for k, js in occurrences.items()):
                    row["bad"].append(f"Stop missed current failure: {path}")
    for k, indexes in occurrences.items():
        if len(indexes) > 1:
            # A second epoch is a legitimate new result. Same epoch is not.
            row["bad"].append(f"duplicate failure message: {k} at {indexes}")
    for path in (p.path(n) for n in (0, 1, 2, 3)):
        if expected.get(path) == "fail" and not any(k[1] == path for k in occurrences):
            row["bad"].append(f"failure never heard: {path}")


def run_main(n):
    row = {"case": "1057", "runner": RUNNER, "version": VERSION, "round": n,
           "hooks": [], "edits": [], "bad": []}
    p = Probe(VERSION, f"1057-{RUNNER}-{VERSION}-{n}")
    try:
        p.start()
        for who in ("A", "B"):
            before = snapshot(p); item = p.hook(who, "SessionStart"); after = snapshot(p)
            row["hooks"].append({"who": who, "before": before, "after": after, **item})
        wait_settled(p)
        attempt = p.count(0) + 1
        p.hold(0, attempt)
        if n % 2:
            proc = p.spawn("retry", p.path(0), "--reason", "environment")
        else:
            proc = p.spawn("run", "--all", "--force", "--wait", "60000")
        wait(lambda: p.count(0) >= attempt, "retry file start", 30)
        edit = {"at": time.time_ns() // 1_000_000, "paths": [p.path(3)], "value": 0}
        p.source(3, 0); edit["saved_at"] = time.time_ns() // 1_000_000; row["edits"].append(edit)
        # In every third row repair one of the original failures during its
        # held run. The old run must still be reported, then the recovery.
        if n % 3 == 0:
            fix = {"at": time.time_ns() // 1_000_000, "paths": [p.path(0)], "value": 1}
            p.source(0, 1); fix["saved_at"] = time.time_ns() // 1_000_000; row["edits"].append(fix)
        calls_between(p, row, 2.4, stop=True)
        p.release(0, attempt)
        proc.wait(timeout=90)
        wait_settled(p)
        for _ in range(3): calls_between(p, row, .3)
        # This snapshot is the sole saved verdict used for comparison. It is
        # intentionally before the plain runner, which writes its own files.
        row["saved_before_plain"] = snapshot(p)
        plain = p.plain()
        row["plain"] = plain
        actual = {x["path"]: x["outcome"] for x in row["saved_before_plain"]["known"] if x["validity"] == "current"}
        row["expected"] = plain["expected"]
        for path, want in plain["expected"].items():
            if actual.get(path) != want:
                row["bad"].append(f"stored/plain mismatch {path}: {actual.get(path)} != {want}")
        failure_delivery(row, p, plain["expected"])
    except Exception:
        row["error"] = traceback.format_exc()
        row["bad"].append("exception")
    finally:
        p.close(f"1057-{VERSION}-{RUNNER}-{n}")
    write_row(row)
    return row


def run_1055(n):
    row = {"case": "1055", "runner": RUNNER, "version": VERSION, "round": n, "bad": []}
    p = Probe(VERSION, f"1055-{RUNNER}-{VERSION}-{n}")
    try:
        p.start()
        p.hook("A", "SessionStart")
        wait_settled(p)
        before = snapshot(p)
        # Give the watcher a real edit and stop at 250 ms, the boundary that
        # previously abandoned its second read.
        p.source(0, 1)
        time.sleep(.25)
        began = time.monotonic(); item = p.hook("A", "Stop"); elapsed = time.monotonic() - began
        after = snapshot(p)
        row.update(seconds=elapsed, text=item["text"], before=before, after=after)
        if any(x["outcome"] == "fail" and x["validity"] == "current" for x in before["known"]) and not item["text"].strip():
            row["bad"].append("first Stop silent beside current failure")
        if item["raw"]["seconds"] > 1.8:
            row["bad"].append(f"hook over 1.8s: {item['raw']['seconds']}")
    except Exception:
        row["error"] = traceback.format_exc(); row["bad"].append("exception")
    finally: p.close(f"1055-{VERSION}-{RUNNER}-{n}")
    write_row(row)
    return row


def run_block(n):
    row = {"case": "block", "runner": RUNNER, "version": VERSION, "round": n, "bad": []}
    p = Probe(VERSION, f"block-{RUNNER}-{VERSION}-{n}")
    try:
        cfg = json.loads((p.root / "squeal.config.json").read_text())
        cfg["stop"] = {"blockOnKnownFailures": True}; p.put("squeal.config.json", json.dumps(cfg))
        p.cmd(["git", "add", "-A"]); p.cmd(["git", "commit", "-qm", "block policy"])
        p.start(); p.hook("A", "SessionStart"); wait_settled(p)
        attempt = p.count(0) + 1; p.hold(0, attempt)
        proc = p.spawn("retry", p.path(0), "--reason", "environment")
        wait(lambda: p.count(0) >= attempt, "block retry", 30)
        item = p.hook("A", "Stop"); row["text"] = item["text"]
        if '"decision":"block"' not in item["text"] and '"decision": "block"' not in item["text"] and "block" not in item["text"].lower():
            row["bad"].append("known failure not blocked beside retry")
        p.release(0, attempt); proc.wait(timeout=90)
    except Exception:
        row["error"] = traceback.format_exc(); row["bad"].append("exception")
    finally: p.close(f"block-{VERSION}-{RUNNER}-{n}")
    write_row(row)
    return row


def main():
    # Three shards of ten rows keep each free runner job near ten minutes.
    start = SHARD * 10 + 1
    stop = min(start + (2 if MODE == "pilot" else 10), ROUNDS + 1)
    rows = []
    # Stable is only a policy control. The Rust repairs are exercised by the
    # base/head rows below; the published TypeScript is not a 1057 oracle.
    if VERSION != "stable":
        for n in range(start, stop):
            rows.append(run_main(n))
        for n in range(start, min(stop, start + (2 if MODE == "pilot" else 10))):
            rows.append(run_1055(n))
    for n in range(start, min(stop, start + (2 if MODE == "pilot" else 10))):
        rows.append(run_block(n))
    if any(r.get("bad") for r in rows) or any(r.get("error") for r in rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
