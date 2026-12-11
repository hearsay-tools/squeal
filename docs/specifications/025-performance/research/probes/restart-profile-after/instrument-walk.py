#!/usr/bin/env python3
"""Throwaway (restart-profile-after probe): extra marks over instrument.py, for the repaired candidate
(23c64bcb38) only. Run from the checkout root after instrument.py. Marks:
- `walk.enter files=N`, one `walk.closure <path> ms=` per runner closure call, `walk.untracked`,
  `walk.stored` around `resolveClosures` (revision.ts): splits the walk phase per file;
- `own.unproven <path>:<reason>` when a start's own-walk record does not prove a list (`provenHere`:
  no-record, view-undefined, view-mismatch, key-mismatch);
- `own.drop <path>:<reason>` when a start walk writes no own-walk record (`ownWalksOf`);
- `view.undefined <path> at=<list path>` when a view cannot be made (an unhashed present path)."""
import sys

def edit(path, pairs, imp):
    s = open(path).read()
    for anchor, new in pairs:
        n = s.count(anchor)
        if n != 1:
            sys.exit(f"{path}: anchor found {n} times: {anchor[:70]!r}")
        s = s.replace(anchor, new)
    if imp not in s:
        i = s.index("\nimport ")
        s = s[: i + 1] + imp + "\n" + s[i + 1 :]
    open(path, "w").write(s)

IMP = 'import { startMark } from "../start-marks.js";'

edit("src/core/scheduler/revision.ts", [
  ("    const views = walkViews(context);\n    const before = new Map<TestFileRef, StoredView>();\n",
   "    const views = walkViews(context);\n    const before = new Map<TestFileRef, StoredView>();\n    startMark(\"walk.enter\", `files=${refs.length}`);\n"),
  ("      const closure = await resolveClosure(context, ref, bound, (reason, notRun) =>\n",
   "      const __c0 = performance.now();\n      const closure = await resolveClosure(context, ref, bound, (reason, notRun) =>\n"),
  ("      if (closure === null) continue;\n      changes.push(...context.keys.setClosure(closure));\n",
   "      startMark(\"walk.closure\", `${ref.path} ms=${(performance.now() - __c0).toFixed(0)} paths=${closure?.paths.length ?? -1}`);\n      if (closure === null) continue;\n      changes.push(...context.keys.setClosure(closure));\n"),
  ("    changes.push(...(await context.keys.trackUntracked()));\n    storeClosures(context, resolved, { closures }, ownWalksOf(context, resolved, before, views));\n",
   "    startMark(\"walk.closures-done\");\n    changes.push(...(await context.keys.trackUntracked()));\n    startMark(\"walk.untracked\");\n    storeClosures(context, resolved, { closures }, ownWalksOf(context, resolved, before, views));\n    startMark(\"walk.stored\");\n"),
], IMP)

edit("src/core/scheduler/proven-walks.ts", [
  ("  const record = ownWalk(ref);\n  if (record === undefined) return false;\n  const view = views(ref, list);\n  if (view === undefined || view !== record.view) return false;\n  const key = index.key(ref);\n  return key === null || key === record.key;\n",
   "  const record = ownWalk(ref);\n  if (record === undefined) { startMark(\"own.unproven\", `${ref.path}:no-record`); return false; }\n  const view = views(ref, list);\n  if (view === undefined || view !== record.view) { startMark(\"own.unproven\", `${ref.path}:${view === undefined ? \"view-undefined\" : \"view-mismatch\"}`); return false; }\n  const key = index.key(ref);\n  if (!(key === null || key === record.key)) startMark(\"own.unproven\", `${ref.path}:key-mismatch`);\n  return key === null || key === record.key;\n"),
], IMP)

edit("src/core/scheduler/walk-view.ts", [
  ("    if (environment === undefined || installed === undefined) return undefined;\n",
   "    if (environment === undefined || installed === undefined) { startMark(\"view.undefined\", `env=${environment === undefined} installed=${installed === undefined} project=${ref.project} at=${ref.path}`); return undefined; }\n"),
  ("        if (listedDirectory(path) !== null) return undefined;\n        if (isFileSync(join(context.root, path) as AbsolutePath)) return undefined;\n",
   "        if (listedDirectory(path) !== null) { startMark(\"view.undefined\", `listing ${path} at=${ref.path}`); return undefined; }\n        if (isFileSync(join(context.root, path) as AbsolutePath)) { startMark(\"view.undefined\", `unhashed ${path} at=${ref.path}`); return undefined; }\n"),
  ("    if (same) walks.push({ testFile: ref, key, view });\n    else dropped.push(ref);\n",
   "    if (same) walks.push({ testFile: ref, key, view });\n    else {\n      dropped.push(ref);\n      startMark(\"own.drop\", `${ref.path}:${prior === undefined ? \"no-prior\" : paths === undefined ? \"no-paths\" : key === null ? \"no-key\" : view === undefined ? \"view-undefined-before\" : !sameList(prior.paths, paths) ? \"list-changed\" : \"view-moved\"}`);\n    }\n"),
], IMP)
print("walk marks added")
