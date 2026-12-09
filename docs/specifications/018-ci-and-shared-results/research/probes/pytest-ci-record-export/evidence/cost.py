"""Throwaway probe (topic pytest-ci-record-export, question 4): recording cost.

Runs one pytest command in a fixture under each recording level, N times
each in rotation, and prints the median wall time and child CPU time (user +
sys), plus whether stdout (timings removed) stayed equal to the plain run:

- plain: no Squeal.
- events: the probe runtime, Squeal's plugin (imports, results), no evidence.
- audit: plus read-time hashing (`open`, `listdir`) and write records.
- audit+cand: plus the import-candidate probes.

usage: python3 cost.py <fixture root> <probe runtime> <out dir> <runs> -- <pytest args...>
"""

import os
import re
import resource
import shutil
import statistics
import subprocess
import sys
import time

root, runtime, out, runs = sys.argv[1:5]
args = sys.argv[sys.argv.index("--") + 1 :]
runs = int(runs)
py = os.path.join(root, ".venv", "bin", "python")
base = {k: v for k, v in os.environ.items() if not k.startswith(("PYTEST", "SQUEAL", "VIRTUAL_ENV", "PYTHON"))}
LEVELS = {
    "plain": {},
    "events": {"PYTHONPATH": runtime},
    "audit": {"PYTHONPATH": runtime, "SQUEAL_PROBE_EVIDENCE": "1"},
    "audit+cand": {"PYTHONPATH": runtime, "SQUEAL_PROBE_EVIDENCE": "1", "SQUEAL_PROBE_CANDIDATES": "1"},
}
TIMING = re.compile(r"\b\d+\.\d+s\b")


def clean():
    for dirpath, dirnames, _ in os.walk(root):
        if dirpath.endswith(".venv"):
            dirnames[:] = []
            continue
        if "__pycache__" in dirnames:
            shutil.rmtree(os.path.join(dirpath, "__pycache__"), ignore_errors=True)


results = {k: {"wall": [], "cpu": []} for k in LEVELS}
outputs = {}
for i in range(runs):
    for level, extra in LEVELS.items():
        env = dict(base, **extra)
        if extra:
            ci = os.path.join(out, f"cost-{level}-{i}")
            shutil.rmtree(ci, ignore_errors=True)
            env.update(SQUEAL_PROBE_CI=ci, SQUEAL_PYTEST_ROOT=os.path.realpath(root))
        clean()
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        t = time.perf_counter()
        p = subprocess.run([py, "-m", "pytest", *args], cwd=root, env=env, capture_output=True, text=True)
        wall = time.perf_counter() - t
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = (after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime)
        results[level]["wall"].append(wall)
        results[level]["cpu"].append(cpu)
        outputs.setdefault(level, TIMING.sub("<t>", p.stdout))
        if extra:
            shutil.rmtree(ci, ignore_errors=True)
plain_w = statistics.median(results["plain"]["wall"])
plain_c = statistics.median(results["plain"]["cpu"])
print("load", os.getloadavg(), "args", args)
for level, r in results.items():
    w, c = statistics.median(r["wall"]), statistics.median(r["cpu"])
    print(f"{level:11s} wall {w:6.2f}s ({(w / plain_w - 1) * 100:+5.0f}%)  cpu {c:6.2f}s ({(c / plain_c - 1) * 100:+5.0f}%)"
          f"  stdout equal: {outputs[level] == outputs['plain']}  walls {[round(x, 2) for x in r['wall']]}")
