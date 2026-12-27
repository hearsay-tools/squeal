#!/usr/bin/env python3
"""Independent row-032-1057/1055 probe.

Every verdict snapshot is read before the plain runner is invoked.  The probe
records raw hook output and the read-only store snapshots for every row.  It is
intended for the GitHub-hosted free runners only.
"""
import json
import os
import re
import shutil
import sqlite3
import subprocess as sp
import time
import traceback
from pathlib import Path
from project import Project, command, wait, W

W = Path(os.environ["GITHUB_WORKSPACE"])
OUT = W / "evidence"
OUT.mkdir(exist_ok=True)
RUNNER = os.environ.get("PROBE_RUNNER", "node")
VERSION = os.environ.get("PROBE_VERSION", "head")
NODE = shutil.which("node")
MODE = os.environ.get("PROBE_MODE", "pilot")
SHARD = int(os.environ.get("PROBE_SHARD", "0"))
SHARD_SIZE = int(os.environ.get("PROBE_SHARD_SIZE", "10"))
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
    if "FAIL" not in s:
        return []
    paths = set(re.findall(r"^\s*FAIL\s+(?:\[[^\]]+\]\s+)?(tests/test_\d{3}(?:\.test\.mjs|\.py))", s, re.M))
    for group in re.finditer(r"^\s*FAIL\s+\d+ checks with one error and location[^\n]*\n(.*?)(?=^\s*(?:FAIL|PASS|RESOLVED|STALE)\s+|\Z)", s, re.M | re.S):
        paths.update(re.findall(r"^\s+(?:\[[^\]]+\]\s+)?(tests/test_\d{3}(?:\.test\.mjs|\.py))", group[1], re.M))
    return sorted(paths)


def owed(snap, session):
    views = {v["path"]: v for v in snap["views"] if v["session_id"] == session}
    return [s["path"] for s in snap["known"] if s["outcome"] == "fail" and s["validity"] == "current"
            and (s["path"] not in views or views[s["path"]]["outcome"] != "fail"
                 or views[s["path"]]["fingerprint"] != s["fingerprint"])]


def hook_args(p, entry):
    if p.version == "stable":
        return [NODE, W / "stable-source/plugins/claude-code/dist" / f"{entry}.mjs"]
    return [*p.bin, "hook", "claude-code", entry]


def batch_stop(p, label):
    """Run Claude Code's stop, stop-slow and waiter at the same instant."""
    packet = json.dumps({"session_id": p.sessions["A"], "cwd": str(p.root),
                         "hook_event_name": "Stop", "stop_hook_active": False,
                         "tool_calls": []})
    entries = ["stop", "stop-slow", "waiter"]
    before = snapshot(p); target = set(owed(before, p.sessions["A"]))
    processes = {}; handles = {}; starts = {}
    for entry in entries:
        out = p.home / f"{label}-{entry}.out"; err = p.home / f"{label}-{entry}.err"
        handles[entry] = (out.open("w"), err.open("w"))
        starts[entry] = (time.time_ns() // 1_000_000, time.monotonic())
        proc = sp.Popen(list(map(str, hook_args(p, entry))), cwd=p.root, env=p.env,
                        stdin=sp.PIPE, stdout=handles[entry][0], stderr=handles[entry][1], text=True)
        proc.stdin.write(packet); proc.stdin.close(); p.children.append(proc)
        processes[entry] = (proc, out, err)
    result = {"event": "Stop", "who": "A", "before": before, "owed": sorted(target), "entries": {}}
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        for entry, (proc, out, err) in processes.items():
            if entry in result["entries"] or proc.poll() is None: continue
            raw = {"exit": proc.returncode, "out": out.read_text(), "err": err.read_text(),
                   "begin": starts[entry][0], "seconds": time.monotonic() - starts[entry][1]}
            result["entries"][entry] = {"raw": raw, "text": text(raw), "failure_paths": paths_in_message(text(raw)),
                                        "decoded": json.loads(raw["out"]) if raw["out"].strip() else None}
        heard = {x for e in result["entries"].values() for x in e["failure_paths"]}
        if all(e in result["entries"] for e in ("stop", "stop-slow")) and target <= heard:
            break
        time.sleep(.01)
    for entry, (proc, out, err) in processes.items():
        if entry not in result["entries"]:
            proc.terminate(); proc.wait(timeout=5)
            raw = {"exit": proc.returncode, "out": out.read_text(), "err": err.read_text(),
                   "begin": starts[entry][0], "seconds": time.monotonic() - starts[entry][1]}
            result["entries"][entry] = {"raw": raw, "text": text(raw), "failure_paths": paths_in_message(text(raw)),
                                        "decoded": json.loads(raw["out"]) if raw["out"].strip() else None,
                                        "cancelled_after_observation": True}
    for out, err in handles.values(): out.close(); err.close()
    result["after"] = snapshot(p)
    result["failure_paths"] = sorted({x for e in result["entries"].values() for x in e["failure_paths"]})
    result["text"] = "\n".join(e["text"] for e in result["entries"].values())
    result["seconds"] = max(e["raw"]["seconds"] for e in result["entries"].values())
    result["raw"] = {"begin": min(e["raw"]["begin"] for e in result["entries"].values()),
                     "seconds": result["seconds"]}
    return result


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
        if self.version == "stable":
            raw = self.cmd([NODE, W / "stable-source/plugins/claude-code/dist" / f"{entry}.mjs"], input=json.dumps(payload), timeout=15)
        else:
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
            row["hooks"].append(batch_stop(p, f"round-{row['round']}"))
            stop_done = True
        time.sleep(.3)


def stop_sources(item, paths):
    return {path: [name for name, entry in item.get("entries", {}).items()
                   if path in entry["failure_paths"]] for path in sorted(paths)}


def failure_delivery(row, p, expected):
    """Check every new failure is heard, once, and Stop never silently passes it."""
    occurrences = {}
    row["untold_until_end"] = []
    row["told_twice"] = []
    edits = row["edits"]
    for i, h in enumerate(row["hooks"]):
        # An edited file belongs to the newest saved edit epoch at this hook.
        paths = h.get("failure_paths", paths_in_message(h.get("text", "")))
        for path in paths:
            n = int(re.search(r"test_(\d+)", path).group(1))
            epoch = sum(path in e["paths"] and e["at"] <= h["raw"]["begin"] for e in edits)
            occurrences.setdefault((h["who"], path, epoch), []).append(i)
        if h["event"] == "Stop":
            owed_paths = set(h.get("owed", []))
            heard = set(paths)
            row["stop_told_by"] = stop_sources(h, owed_paths)
            if owed_paths - heard:
                row["untold_until_end"].extend(sorted(owed_paths - heard))
                row["bad"].append(f"Stop missed untold current failures: {sorted(owed_paths - heard)}")
            for name, entry in h.get("entries", {}).items():
                if name == "waiter":
                    continue
                if entry["raw"]["seconds"] > 1.8:
                    row["bad"].append(f"hook over 1.8s: Stop trio {entry['raw']['seconds']}")
    for k, indexes in occurrences.items():
        if len(indexes) > 1:
            row["told_twice"].append({"key": k, "hooks": indexes})
    for path in (p.path(n) for n in (0, 1, 2, 3)):
        if expected.get(path) == "fail" and not any(k[1] == path for k in occurrences):
            row["untold_until_end"].append(path)
    if row["told_twice"]:
        row["bad"].append(f"duplicate failure messages: {row['told_twice']}")
    if row["untold_until_end"]:
        row["bad"].append(f"failures never heard: {row['untold_until_end']}")


def run_main(n):
    row = {"case": "1057", "runner": RUNNER, "version": VERSION, "round": n,
           "hooks": [], "edits": [], "bad": []}
    p = Probe(VERSION, f"1057-{RUNNER}-{VERSION}-{n}")
    try:
        p.start()
        for who in ("A", "B"):
            before = snapshot(p); item = p.hook(who, "SessionStart"); after = snapshot(p)
            row["hooks"].append({"who": who, "before": before, "after": after, **item})
        before = snapshot(p); item = p.hook("A", "UserPromptSubmit"); after = snapshot(p)
        row["hooks"].append({"who": "A", "before": before, "after": after, **item})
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
        row["stored_plain_differences"] = [path for path, want in plain["expected"].items() if actual.get(path) != want]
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
        p.hook("A", "UserPromptSubmit")
        wait_settled(p)
        before = snapshot(p)
        # Give the watcher a real edit and stop at 250 ms, the boundary that
        # previously abandoned its second read.
        p.source(0, 1)
        time.sleep(.25)
        began = time.monotonic(); item = batch_stop(p, f"1055-{n}"); elapsed = time.monotonic() - began
        row.update(seconds=elapsed, text=item["text"], before=before, after=item["after"], stop=item)
        row["stop_told_by"] = stop_sources(item, item["owed"])
        row["silent_with_owed_failure"] = bool(owed(before, p.sessions["A"]) and not item["failure_paths"])
        for name, entry in item["entries"].items():
            if name == "waiter":
                continue
            if entry["raw"]["seconds"] > 1.8:
                row["bad"].append(f"hook over 1.8s: {entry['raw']['seconds']}")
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
        p.start(); p.hook("A", "SessionStart"); p.hook("A", "UserPromptSubmit"); wait_settled(p)
        attempt = p.count(0) + 1; p.hold(0, attempt)
        proc = p.spawn("retry", p.path(0), "--reason", "environment")
        wait(lambda: p.count(0) >= attempt, "block retry", 30)
        item = batch_stop(p, f"block-{n}"); row["text"] = item["text"]; row["stop"] = item
        decision = item["entries"].get("stop", {}).get("decoded", {}) or {}
        if decision.get("decision") != "block":
            row["bad"].append("known failure not blocked beside retry")
        p.release(0, attempt); proc.wait(timeout=90)
    except Exception:
        row["error"] = traceback.format_exc(); row["bad"].append("exception")
    finally: p.close(f"block-{VERSION}-{RUNNER}-{n}")
    write_row(row)
    return row


def main():
    global VERSION
    # Three shards of ten rows keep each free runner job near ten minutes.
    start = SHARD * SHARD_SIZE + 1
    stop = min(start + (2 if MODE == "pilot" else SHARD_SIZE), ROUNDS + 1)
    rows = []
    versions = ("base", "head") if VERSION == "paired" else (VERSION,)
    for n in range(start, stop):
        order = versions if n % 2 else tuple(reversed(versions))
        for version in order:
            old = VERSION; VERSION = version
            if version != "stable":
                rows.append(run_main(n)); rows.append(run_1055(n))
            rows.append(run_block(n))
            VERSION = old
    if any(r.get("error") for r in rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
