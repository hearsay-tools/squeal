#!/usr/bin/env python3
"""Throwaway (restart-profile-0.1.800 probe): run from a Squeal checkout root AFTER instrument.py and
instrument-sw.py. Splits `resolveClosures` (the (a) "walk" phase that stays 2.1 to 2.4 s with no file to walk)
and `WorktreeKeys.trackUntracked`/`track`: paths offered and kept, the seed (hashing), the ignore check (git)."""
import sys

def edit(path, pairs, imp=None):
    s = open(path).read()
    for a, b in pairs:
        if s.count(a) != 1:
            sys.exit(f"{path}: anchor found {s.count(a)} times: {a[:70]!r}")
        s = s.replace(a, b)
    if imp and imp not in s:
        i = s.index("\nimport ")
        s = s[: i + 1] + imp + "\n" + s[i + 1 :]
    open(path, "w").write(s)

M = lambda l, x="": f'startMark("{l}"{", " + x if x else ""});'
edit("src/core/scheduler/keying.ts", [
  ("    this.#untracked.clear();\n    for (const path of paths) if (this.#dropped.has(path)) this.#inherit(path);\n",
   "    " + M("track.enter", "`untracked=${this.#untracked.size} paths=${paths.length}`") + "\n    this.#untracked.clear();\n    for (const path of paths) if (this.#dropped.has(path)) this.#inherit(path);\n"),
  ("    this.#release();\n    return paths.length === 0 ? [] : this.index.rekey(paths);\n",
   "    " + M("track.tracked") + "\n    this.#release();\n    " + M("track.released") + "\n    const __r = paths.length === 0 ? [] : this.index.rekey(paths);\n    " + M("track.rekeyed", "`changes=${__r.length}`") + "\n    return __r;\n"),
  ("    if (untracked.length === 0) return;\n    try {\n      await this.#seed(untracked);\n",
   "    " + M("track.unhashed", "`unhashed=${untracked.length}`") + "\n    if (untracked.length === 0) return;\n    try {\n      await this.#seed(untracked);\n      " + M("track.seeded") + "\n"),
  ("    const ignored = await checkIgnored(this.options.root, untracked);\n    const before = this.#extra.size;\n",
   "    const ignored = await checkIgnored(this.options.root, untracked);\n    " + M("track.ignore-checked", "`ignored=${ignored.length}`") + "\n    const before = this.#extra.size;\n"),
], 'import { startMark } from "../start-marks.js";')
edit("src/core/scheduler/revision.ts", [
  ("  const batch = context.batchListChanges ?? ((work) => work());\n  return batch(async () => {\n",
   "  const batch = context.batchListChanges ?? ((work) => work());\n  " + M("resolve.enter", "`refs=${refs.length}`") + "\n  return batch(async () => {\n"),
], 'import { startMark } from "../start-marks.js";')
print("instrument-track applied")
