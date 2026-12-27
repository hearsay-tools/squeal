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
for key, got in sorted(per_job.items()):
    version, runner, job = key
    expected_cases = {"block"} if version == "stable" else {"1057", "1055", "block"}
    expected = expected_rounds * len(expected_cases)
    if len(got) != expected:
        failures.append(f"{job}: expected {expected} rows, got {len(got)}")
    for row in got:
        if row.get("bad") or row.get("error"):
            failures.append(json.dumps({"job": job, "round": row.get("round"), "case": row.get("case"), "bad": row.get("bad"), "error": row.get("error")}))

with open("comparison.log", "w") as out:
    out.write(f"mode={mode} rows={len(rows)} jobs={len(per_job)}\n")
    for key, got in sorted(per_job.items()):
        out.write(json.dumps({"job": key[2], "version": key[0], "runner": key[1], "rows": len(got)}) + "\n")
    for failure in failures:
        out.write("FAIL " + failure + "\n")
    if not failures:
        out.write("PASS all rows present and all comparisons clean\n")
print(Path("comparison.log").read_text(), end="")
if failures:
    raise SystemExit(1)
