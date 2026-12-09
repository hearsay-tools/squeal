"""Throwaway probe (topic pytest-ci-record-export, question 4).

For each test file of a daemon export (`squeal export`, closure lists as the
key holds them), counts the closure inputs each evidence rule certifies in a
clean checkout of the same commit (`here`), given the evidence a CI run's
Python audit hook wrote (`_squeal_evidence.py`, `evidence.cjs`'s format):

- `endpoints` (D30-D34 alone, simulated with nothing changed during the run):
  an input present here, tracked, and not touched; never an absent path.
- `audit`: the run's read-time evidence equals here, conflicts and written
  paths dropped as `readRecorded` drops them; or an absent path whose
  directory listing evidence equals here (the names prove its absence).
- `both`: `audit` or `endpoints`.
- `all`: `both`, or (simulated, not in D33 today) an absent path that no
  hooked process wrote, certified by its directory's listing being equal at
  both ends and to the commit when ignored names such as `__pycache__` are
  left out of the listing.

usage: python3 certify.py <export.json.gz> <here checkout> <evidence dir>...
"""

import gzip
import hashlib
import json
import os
import subprocess
import sys

export, here_root = sys.argv[1:3]
evidence_dirs = sys.argv[3:]
here_root = os.path.realpath(here_root)
tracked = set(subprocess.run(["git", "ls-files", "-z"], cwd=here_root, capture_output=True, text=True).stdout.split("\0"))


def blob(rel):
    p = os.path.join(here_root, rel)
    if not os.path.isfile(p):
        return None
    data = open(p, "rb").read()
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def names_hash(rel_dir):
    p = os.path.join(here_root, rel_dir)
    try:
        names = sorted(os.listdir(p))
    except OSError:
        return hashlib.sha1(b"\0absent").hexdigest()
    return hashlib.sha1("\0".join(names).encode()).hexdigest()


values, conflicting, written, trees = {}, set(), set(), set()
for d in evidence_dirs:
    for name in os.listdir(d):
        for line in open(os.path.join(d, name)):
            try:
                rec = json.loads(line)
            except ValueError:
                continue
            for path, v in (rec.get("e") or {}).items():
                if path in values and values[path] != v:
                    conflicting.add(path)
                values.setdefault(path, v)
            written.update(rec.get("w") or [])
            trees.update(rec.get("t") or [])
withheld = "" in trees


def evidence(path):
    if withheld or path in conflicting or path in written:
        return "none"
    return values.get(path, "none")


def listing_of(path):
    d = os.path.dirname(path)
    return "./" if d == "" else d + "/"


data = json.load(gzip.open(export))
rows = []
totals = {"files": 0, "endpoints": 0, "audit": 0, "both": 0, "all": 0}
missing_examples = {}
for tf in data["testFiles"]:
    paths = tf["closure"]["paths"]
    counts = {"inputs": len(paths), "absent": 0, "endpoints": 0, "audit": 0, "both": 0, "all": 0}
    left = []
    for p in paths:
        h = names_hash(p[:-1] if p != "./" else "") if p.endswith("/") else blob(p)
        absent = h is None
        counts["absent"] += absent
        by_end = (not absent) and (p in tracked) and p not in written and not withheld
        ev = evidence(p)
        by_audit = ev != "none" and ev == h
        if not by_audit and absent:
            lst = listing_of(p)
            by_audit = evidence(lst) != "none" and evidence(lst) == names_hash(lst[:-1] if lst != "./" else "")
        counts["endpoints"] += by_end
        counts["audit"] += by_audit
        counts["both"] += by_end or by_audit
        by_absent_ends = absent and p not in written and not withheld
        counts["all"] += by_end or by_audit or by_absent_ends
        if not (by_end or by_audit):
            left.append(p)
    rows.append({"file": tf["path"], **counts, "left_out_by_both": left[:6]})
    totals["files"] += 1
    for k in ("endpoints", "audit", "both", "all"):
        totals[k] += counts[k] == counts["inputs"]
for r in rows:
    print(json.dumps(r))
print(json.dumps({"files_fully_certified": totals}))
