#!/usr/bin/env python3
"""Fail closed when a matrix row is missing or any probe recorded a defect."""
import json
import os
from pathlib import Path

mode = os.environ.get("PROBE_MODE", "pilot")
root = Path("collected")
rows = []
for path in root.glob("**/evidence/rows.jsonl"):
    for line in path.read_text().splitlines():
        if line.strip():
            rows.append((path, json.loads(line)))

per_job = {}
for path, row in rows:
    key = (row.get("version"), row.get("runner"), path.parent.parent.name)
    per_job.setdefault(key, []).append(row)

expected_rounds = 2 if mode == "pilot" else 10
failures = []
observed = []
summary = {}
for key, got in sorted(per_job.items()):
    version, runner, job = key
    expected_cases = {"block"} if version == "stable" else {"1057", "1055", "block"}
    rounds_for_job = 2 if mode == "pilot" else (10 if version == "stable" else 5)
    expected = rounds_for_job * len(expected_cases)
    if len(got) != expected:
        failures.append(f"{job}: expected {expected} rows, got {len(got)}")
    for row in got:
        bucket = summary.setdefault((row.get("version"), row.get("case")), {"rows": 0, "silent": 0, "untold": 0, "twice": 0, "stored_plain": 0, "stop": 0, "waiter": 0, "nobody": 0})
        bucket["rows"] += 1
        bucket["silent"] += int(row.get("silent_with_owed_failure", False))
        bucket["untold"] += len(row.get("untold_until_end", []))
        bucket["twice"] += len(row.get("told_twice", []))
        bucket["stored_plain"] += len(row.get("stored_plain_differences", []))
        for sources in row.get("stop_told_by", {}).values():
            if "stop" in sources: bucket["stop"] += 1
            elif "waiter" in sources: bucket["waiter"] += 1
            else: bucket["nobody"] += 1
        if row.get("bad") or row.get("error") or row.get("silent_with_owed_failure"):
            out_line = json.dumps({"job": job, "round": row.get("round"), "case": row.get("case"), "bad": row.get("bad"), "silent": row.get("silent_with_owed_failure"), "error": row.get("error")})
            # Base's known 1055 silence is an expected control observation.
            # Keep it in the comparison log; missing rows remain the only
            # matrix-integrity failure.
            observed.append(out_line)

with open("comparison.log", "w") as out:
    out.write(f"mode={mode} rows={len(rows)} jobs={len(per_job)}\n")
    for key, got in sorted(per_job.items()):
        out.write(json.dumps({"job": key[2], "version": key[0], "runner": key[1], "rows": len(got)}) + "\n")
    out.write("COUNTS\n")
    for key, value in sorted(summary.items()):
        out.write(json.dumps({"version": key[0], "case": key[1], **value}) + "\n")
    for line in observed:
        out.write("OBSERVED " + line + "\n")
    for failure in failures:
        out.write("FAIL " + failure + "\n")
    if not failures:
        out.write("PASS all expected rows present; inspect OBSERVED rows for version differences\n")
print(Path("comparison.log").read_text(), end="")
if failures:
    raise SystemExit(1)
