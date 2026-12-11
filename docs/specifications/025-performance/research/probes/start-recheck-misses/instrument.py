#!/usr/bin/env python3
"""Throwaway (start-recheck-misses probe): adds a miss dump to a Squeal checkout.
Run from the checkout root. With SQUEAL_MISS_DUMP=<file> a start's baseline and
dormant lookup append one JSON line per test file of the first lookup: its key
parts at the first lookup and, for a recheck file, after the recheck. Not product code."""
import sys

def edit(path, pairs, imp):
    s = open(path).read()
    for anchor, new in pairs:
        n = s.count(anchor)
        if n != 1:
            sys.exit(f"{path}: anchor found {n} times: {anchor[:70]!r}")
        s = s.replace(anchor, new)
    i = s.index("\nimport ")
    s = s[: i + 1] + imp + "\n" + s[i + 1 :]
    open(path, "w").write(s)

open("src/core/scheduler/miss-dump.ts", "w").write(open(sys.argv[1]).read())

edit("src/core/scheduler/bootstrap.ts", [
  ("  const first = lookup(refs);\n",
   "  const first = lookup(refs);\n  const __first = __D.firstParts(context, first, fromStore, previousKeys, unresolved);\n"),
  ("  await resolveClosures(context, unprovenWalks(context, recheck), failures, bound);\n",
   "  const __walk = unprovenWalks(context, recheck);\n  await resolveClosures(context, __walk, failures, bound);\n"),
  ("  for (const file of misses) {\n    const previous",
   "  __D.recheckParts(context, __first, recheck, __walk, misses, previousKeys);\n  for (const file of misses) {\n    const previous"),
  ("  const back = keys.settleTentative((ref) => {",
   "  __D.dormantParts(context, ledger, listing.testFiles, misses);\n  const back = keys.settleTentative((ref) => {"),
  ("      keys.setClosure({ testFile: ref, paths: record.closure.paths }, true);\n      fromStore.add",
   "      keys.setClosure({ testFile: ref, paths: record.closure.paths, ...__D.packagesOf(ref) }, true);\n      fromStore.add"),
  ("    const stored = { testFile: ref, paths: record.closure.paths };\n",
   "    const stored = { testFile: ref, paths: record.closure.paths, ...__D.packagesOf(ref) };\n"),
  ("  await commitLast(ledger, { refined: number }, retry);\n",
   "  await commitLast(ledger, { refined: number }, retry);\n  __D.savePackages(context, refs);\n"),
], 'import * as __D from "./miss-dump.js";')
print("instrumented")
