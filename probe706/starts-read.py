"""PROBE BRANCH ONLY (032-1413): the rounds of starts.mjs by arm. Round 0 and the one with perf (99) do not count."""
import glob
import json
import statistics
import sys

arms = {}
for path in sorted(glob.glob(f"{sys.argv[1]}/starts-*.json")):
    row = json.load(open(path))
    if 1 <= row["round"] <= 90:
        arms.setdefault(row["arm"], []).append(row)
for arm, rows in arms.items():
    print(f"=== {arm}, {len(rows)} restarts")
    for what in ["process", "store", "listens", "registered", "took"]:
        all = [r[what] for r in rows if r[what] is not None]
        if all:
            print(f"  {what:10} median {statistics.median(all):6.0f}  {sorted(all)}")
    for part in ["before", "after"]:
        names = {n for r in rows for n in r[part]}
        cpu = {n: statistics.median([r[part].get(n, 0) for r in rows]) for n in names}
        top = sorted(cpu.items(), key=lambda x: -x[1])[:8]
        print(f"  processor ms, {part} registered:", ", ".join(f"{n} {t:.0f}" for n, t in top if t >= 30))
    bad = [r["code"] for r in rows if r["code"] != 0]
    if bad:
        print("  EXIT CODES", bad)
