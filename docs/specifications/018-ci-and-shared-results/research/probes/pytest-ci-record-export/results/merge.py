"""Throwaway probe (topic pytest-ci-record-export, question 3).

Runs every group of an item-level split (pytest-split `--splits N --group i`
or pytest-shard `--shard-id i --num-shards N`) as its own CI job with the
probe runtime, then merges per test file across the jobs:

- the file's items before selection must be the same in every job;
- the items that ran (teardown reported) across all jobs must be exactly that
  set, each in one job only;
- the merged observed closure (union of every job's edges) is compared with
  the closure of one unsplit run (`<reference>.ci`, written by results.py).

usage: python3 merge.py <fixture root> <probe runtime> <out dir> <reference events dir> <split|shard> <N> [-- extra args]
"""

import json
import os
import shutil
import subprocess
import sys
from collections import defaultdict

root, runtime, out, reference, kind, n = sys.argv[1:7]
extra = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
n = int(n)
root = os.path.realpath(root)
inside = root + os.sep
py = os.path.join(root, ".venv", "bin", "python")
base_env = {k: v for k, v in os.environ.items() if not k.startswith(("PYTEST", "SQUEAL", "VIRTUAL_ENV", "PYTHON"))}


def rel(p):
    if p is None:
        return None
    r = os.path.realpath(p)
    return r[len(inside):] if r.startswith(inside) else None


def load_dir(d):
    evs = []
    for f in sorted(os.listdir(d)):
        with open(os.path.join(d, f)) as fh:
            for line in fh:
                try:
                    evs.append(json.loads(line))
                except ValueError:
                    pass
    return evs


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
            x = todo.pop()
            if x is None or x in seen:
                continue
            seen.add(x)
            todo.extend(children.get(x, ()))
        result[f] = sorted(seen)
    return result


jobs = []
for i in range(n):
    ci = os.path.join(out, f"{kind}{n}-{i}.ci")
    shutil.rmtree(ci, ignore_errors=True)
    sel = ["--splits", str(n), "--group", str(i + 1)] if kind == "split" else ["--shard-id", str(i), "--num-shards", str(n)]
    env = dict(base_env, PYTHONPATH=runtime, SQUEAL_PROBE_CI=ci, SQUEAL_PYTEST_ROOT=root)
    subprocess.run([py, "-m", "pytest", *sel, *extra, "tests"], cwd=root, env=env, capture_output=True, timeout=1200)
    jobs.append(load_dir(os.path.join(ci, "events")))

before_sets = []
ran = defaultdict(list)  # nodeid -> jobs
item_file = {}
for j, evs in enumerate(jobs):
    sel = next(e for e in evs if e["type"] == "selection")
    before_sets.append({rel(p): c for p, c in sel["before"].items()})
    for e in evs:
        if e["type"] == "collected":
            for it in e["items"]:
                item_file[it["nodeid"]] = rel(it["path"])
        if e["type"] == "phase" and e["when"] == "teardown":
            ran[e["nodeid"]].append(j)

same_before = all(b == before_sets[0] for b in before_sets)
per_file = defaultdict(list)
for nodeid, js in ran.items():
    per_file[item_file[nodeid]].append((nodeid, js))
merged_ok = []
problems = []
for f, count in before_sets[0].items():
    got = per_file.get(f, [])
    twice = [x for x, js in got if len(js) > 1]
    if len(got) == count and not twice:
        merged_ok.append(f)
    else:
        problems.append({"file": f, "expected": count, "ran": len(got), "twice": twice})

ref = closures(load_dir(os.path.join(reference, "events")), merged_ok)
mine = closures([e for evs in jobs for e in evs], merged_ok)
differ = [f for f in merged_ok if ref[f] != mine[f]]
print(json.dumps({"kind": kind, "jobs": n, "same_items_before_in_every_job": same_before, "files": len(before_sets[0]),
                  "merged_whole": len(merged_ok), "problems": len(problems), "closure_differs_from_unsplit": len(differ),
                  "example_differ": differ[:3]}))
