"""Throwaway probe (topic pytest-ci-record-export, questions 2 and 3).

Compares, per test file, what one CI-shaped pytest invocation records (probe
runtime, one events file per process) with what the daemon's own command
records (batches of 5 files, `-c <config> -p squeal_pytest
--continue-on-collection-errors ... --maxfail=0 -n 0 --no-cov`):

- the checks (node id after `::`) and their outcomes, joined as `report.ts`
  joins phases (setup or teardown failure = fail; skip; call);
- whether the file ran whole (items before and after every plugin's
  selection, the probe's `selection` record) and completed;
- the observed closure: reachability over import, spawned edges from the
  file and the conftests above it, as `observed.ts` `observeBatch` does.

The CI side groups processes by session: an xdist controller and the workers
whose parent it is are one session; their phases are deduplicated by
(node id, phase).

usage: python3 results.py <fixture root> <bundle dist/pytest> <probe runtime> <out dir> <name> -- <pytest args...>
"""

import json
import os
import shutil
import subprocess
import sys
from collections import defaultdict

root, bundle, runtime, out, name = sys.argv[1:6]
args = sys.argv[sys.argv.index("--") + 1 :]
root = os.path.realpath(root)
inside = root + os.sep
py = os.path.join(root, ".venv", "bin", "python")
base_env = {k: v for k, v in os.environ.items() if not k.startswith(("PYTEST", "SQUEAL", "VIRTUAL_ENV", "PYTHON"))}
os.makedirs(out, exist_ok=True)


def rel(p):
    if p is None:
        return None
    r = os.path.realpath(p)
    return r[len(inside):] if r.startswith(inside) else None


def load(files):
    events = []
    for f in files:
        with open(f) as fh:
            for line in fh:
                try:
                    events.append(json.loads(line))
                except ValueError:
                    pass
    return events


def outcome(phases):
    by = {p["when"]: p for p in phases}
    s, c, t = by.get("setup"), by.get("call"), by.get("teardown")
    o = "pass"
    if s and s["outcome"] == "failed":
        o = "fail"
    elif (s and s["outcome"] == "skipped") or (c and c["outcome"] == "skipped"):
        o = "skip"
    elif c and c["outcome"] == "failed":
        o = "fail"
    if t and t["outcome"] == "failed":
        o = "fail"
    return o


def closures(events, files):
    children = defaultdict(set)
    conftests = set()
    for e in events:
        if e["type"] == "spawned":
            children[rel(e["ctx"])].add(rel(e["to"]))
        elif e["type"] == "import":
            to = rel(e["to"])
            if to and to.endswith("conftest.py"):
                conftests.add(to)
            src = rel(e["from"]) if e["from"] else rel(e["ctx"])
            if src is not None:
                children[src].add(to)
    result = {}
    for f in files:
        d = os.path.dirname(f)
        roots = [f] + [c for c in conftests if d == os.path.dirname(c) or d.startswith(os.path.dirname(c) + "/") or os.path.dirname(c) == ""]
        seen, todo = set(), list(roots)
        while todo:
            n = todo.pop()
            if n is None or n in seen:
                continue
            seen.add(n)
            todo.extend(children.get(n, ()))
        result[f] = sorted(seen)
    return result


def report(events):
    """Per file: whole, completed, checks {name: outcome}, from one session's events."""
    items = {}
    for e in events:
        if e["type"] == "collected":
            for it in e["items"]:
                items[it["nodeid"]] = rel(it["path"])
    phases = defaultdict(dict)
    for e in events:
        if e["type"] == "phase":
            phases[e["nodeid"]][e["when"]] = e
    before, after = defaultdict(int), defaultdict(int)
    selections = [e for e in events if e["type"] == "selection"]
    for e in selections[:1]:  # every xdist worker selects the same items
        for p, n in e["before"].items():
            before[rel(p)] += n
        for p, n in e["after"].items():
            after[rel(p)] += n
    collected_modules = {rel(e["path"]) for e in events if e["type"] == "collect" and e["kind"] == "Module"}
    files = {}
    for f in sorted(x for x in collected_modules if x):
        own = [n for n, p in items.items() if p == f]
        done = all("teardown" in phases[n] for n in own)
        files[f] = {
            "whole": (before.get(f, 0) == after.get(f, 0)) if selections else None,
            "items": len(own),
            "completed": done,
            "checks": {n.split("::", 1)[1]: outcome(list(phases[n].values())) for n in own if done},
        }
    return files


def clean_tree():
    for dirpath, dirnames, _ in os.walk(root):
        if "/.venv" in dirpath or dirpath.endswith(".venv"):
            dirnames[:] = []
            continue
        if "__pycache__" in dirnames:
            shutil.rmtree(os.path.join(dirpath, "__pycache__"), ignore_errors=True)


# CI side: one invocation, the probe runtime.
ci_dir = os.path.join(out, f"{name}.ci")
shutil.rmtree(ci_dir, ignore_errors=True)
env = dict(base_env, PYTHONPATH=runtime, SQUEAL_PROBE_CI=ci_dir, SQUEAL_PYTEST_ROOT=root)
clean_tree()
p = subprocess.run([py, "-m", "pytest", *args], cwd=root, env=env, capture_output=True, text=True, timeout=1200)
ci_events = load(sorted(os.path.join(ci_dir, "events", f) for f in os.listdir(os.path.join(ci_dir, "events"))))
procs = defaultdict(list)
for f in sorted(os.listdir(os.path.join(ci_dir, "events"))):
    procs[int(f.split(".")[0])] = load([os.path.join(ci_dir, "events", f)])
ci_records = {pid: next((e for e in evs if e["type"] == "ci"), None) for pid, evs in procs.items()}
nested = [pid for pid, r in ci_records.items() if r and r["ppid"] in procs and not r.get("worker")]
ci_report = report([e for pid, evs in procs.items() if pid not in nested for e in evs])
ci_closures = closures([e for pid, evs in procs.items() if pid not in nested for e in evs], list(ci_report))

# Daemon side: batches of 5 of the files the CI run ran whole, the daemon's command shape.
files = sorted(f for f, r in ci_report.items() if r["items"] or r["whole"])
config = os.path.join(root, "pyproject.toml")
d_events_all = {}
d_closures = {}
d_report = {}
cache = os.path.join(out, f"{name}.daemon-cache")
for i in range(0, len(files), 5):
    batch = files[i : i + 5]
    events_file = os.path.join(out, f"{name}.daemon-{i // 5}.jsonl")
    if os.path.exists(events_file):
        os.remove(events_file)
    denv = dict(base_env, PYTHONPATH=bundle, SQUEAL_PYTEST_EVENTS=events_file, SQUEAL_PYTEST_ROOT=root,
                PYTHONPYCACHEPREFIX=cache, VIRTUAL_ENV=os.path.join(root, ".venv"))
    cmd = [py, "-m", "pytest", "-c", config, "-p", "squeal_pytest", "--continue-on-collection-errors",
           "--maxfail=0", "-n", "0", "--no-cov", "-o", f"cache_dir={cache}/.pc",
           *[os.path.join(root, f) for f in batch]]
    subprocess.run(cmd, cwd=root, env=denv, capture_output=True, text=True, timeout=600)
    evs = load([events_file])
    r = report(evs)
    d_report.update({f: r[f] for f in batch if f in r})
    d_closures.update(closures(evs, batch))
    os.remove(events_file)
shutil.rmtree(cache, ignore_errors=True)

summary = {"name": name, "args": args, "exit": p.returncode, "processes": len(procs), "nested": len(nested),
           "ci_files": len(ci_report), "not_whole": [], "not_completed": [], "checks_differ": [],
           "closure_differ": [], "equal": 0}
for f, r in ci_report.items():
    if r["whole"] is False:
        summary["not_whole"].append(f)
        continue
    if not r["completed"]:
        summary["not_completed"].append(f)
        continue
    d = d_report.get(f)
    if d is None or d["checks"] != r["checks"]:
        summary["checks_differ"].append({"file": f, "ci": r["checks"], "daemon": None if d is None else d["checks"]})
        continue
    if ci_closures.get(f) != d_closures.get(f):
        a, b = set(ci_closures.get(f, [])), set(d_closures.get(f, []))
        summary["closure_differ"].append({"file": f, "ci_only": sorted(a - b), "daemon_only": sorted(b - a)})
        continue
    summary["equal"] += 1
with open(os.path.join(out, f"{name}.summary.json"), "w") as fh:
    json.dump(summary, fh, indent=1)
short = {k: (len(v) if isinstance(v, list) and k != "args" else v) for k, v in summary.items()}
print(json.dumps(short))
