#!/usr/bin/env python3
"""Throwaway (restart-profile-wave18, copied from ../start-writes with the 0.1.793 feed anchors; start-writes probe, spec 025 rows 025-60 and 025-61): run from a Squeal checkout root AFTER
instrument.py (copied from ../restart-profile-after/). Adds `trace-mark` lines (ignored by marks.mjs):
- every scheduler Mutex turn: ask, take, free, with its operation and the queue count;
- the change feed's start: watch made, start reconciliation delivered; the loop's batch in and out;
- in deferredStart's commit: per SQL statement shape, calls and ms inside node:sqlite (`stmt` lines),
  and the transaction's COMMIT.
With SW_SERVE_FIRST=1 at build time (an estimate only, never product): the feed's start does not await its
start reconciliation, so `loop.start` returns before the dormant lookup's lock turn ends."""
import os, sys

def edit(path, pairs):
    s = open(path).read()
    for a, b in pairs:
        n = s.count(a)
        if n != 1:
            sys.exit(f"{path}: anchor found {n} times: {a[:70]!r}")
        s = s.replace(a, b)
    open(path, "w").write(s)

def add_import(path, imp):
    s = open(path).read()
    s = imp + "\n" + s
    open(path, "w").write(s)

# trace marks and statement stats
with open("src/core/start-marks.ts", "a") as f:
    f.write(r'''
/** TEMPORARY (start-writes probe): a trace line marks.mjs ignores. */
export function traceMark(label: string, extra = ""): void {
  if (!on) return;
  writeSync(1, `trace-mark ${label} t=${performance.now().toFixed(1)}${extra === "" ? "" : ` ${extra}`}\n`);
}

/** TEMPORARY (start-writes probe): per statement shape, calls and ms, while `stmtStats` is set. */
export const stmtProbe: { stats: Map<string, { n: number; ms: number }> | null } = { stats: null };
export function stmtTimed<T>(sql: string, fn: () => T): T {
  const stats = stmtProbe.stats;
  if (stats === null) return fn();
  const t = performance.now();
  try {
    return fn();
  } finally {
    const key = sql.replace(/\s+/g, " ").trim().slice(0, 90);
    const e = stats.get(key) ?? { n: 0, ms: 0 };
    e.n += 1;
    e.ms += performance.now() - t;
    stats.set(key, e);
  }
}
export function stmtDump(label: string): void {
  const stats = stmtProbe.stats;
  stmtProbe.stats = null;
  if (!on || stats === null) return;
  let total = 0;
  for (const [sql, e] of [...stats].sort((a, b) => b[1].ms - a[1].ms)) {
    total += e.ms;
    writeSync(1, `stmt ${label} n=${e.n} ms=${e.ms.toFixed(1)} sql=${sql}\n`);
  }
  writeSync(1, `stmt ${label} total-ms=${total.toFixed(1)}\n`);
}
''')

edit("src/core/scheduler/mutex.ts", [
  ("    this.#count += 1;\n    this.#counted?.(this.#count);\n    const next = this.#tail.then(() => {\n      this.#turn += 1;\n",
   "    const __op = (operation ?? \"-\").replace(/\\s+/g, \"_\");\n    this.#count += 1;\n    traceMark(\"lock.ask\", `op=${__op} count=${this.#count}`);\n    this.#counted?.(this.#count);\n    const next = this.#tail.then(() => {\n      traceMark(\"lock.take\", `op=${__op}`);\n      this.#turn += 1;\n"),
  ("    this.#tail = next.then(this.#free, this.#free);\n    return next;\n",
   "    this.#tail = next.then(this.#free, this.#free);\n    next.then(() => traceMark(\"lock.free\", `op=${__op}`), () => traceMark(\"lock.free\", `op=${__op} rejected`));\n    return next;\n"),
])
add_import("src/core/scheduler/mutex.ts", 'import { traceMark } from "../start-marks.js";')

serve_first = os.environ.get("SW_SERVE_FIRST") == "1"
_loop = open("src/core/daemon-loop/index.ts").read()
if "await started.startWatching();" in _loop:
    # Wave 18 (row 025-52, 0.1.793): the loop calls startWatching, then queues the start pass itself.
    edit("src/core/daemon-loop/index.ts", [
      ("    await started.startWatching();\n", "    await started.startWatching();\n    traceMark(\"feed.watching\");\n"),
      ("    await pass;\n", "    await pass;\n    traceMark(\"feed.reconciled\");\n"),
    ])
else:
    edit("src/core/watcher/change-feed.ts", [
      ("    if (this.closed) return;\n    // Review wave 10d, S1:",
       "    traceMark(\"feed.watching\");\n    if (this.closed) return;\n    // Review wave 10d, S1:"),
      ('    await this.reconcile("interval");\n  }\n',
       ('    void this.reconcile("interval").then(() => traceMark("feed.reconciled"), () => {});\n    traceMark("feed.serve-first");\n  }\n'
        if serve_first else
        '    await this.reconcile("interval");\n    traceMark("feed.reconciled");\n  }\n')),
    ])

if "await started.startWatching();" not in _loop:
    add_import("src/core/watcher/change-feed.ts", 'import { traceMark } from "../start-marks.js";')

# 0.1.793 (row 025-52) moved the feed's creation into startLoop, two spaces less indented.
_ind = "        " if "        onBatch: async (batch) => {\n" in open("src/core/daemon-loop/index.ts").read() else "      "
edit("src/core/daemon-loop/index.ts", [
  (_ind + "onBatch: async (batch) => {\n" + _ind + "  await scheduler.handleBatch(batch);\n",
   _ind + "onBatch: async (batch) => {\n" + _ind + "  traceMark(\"loop.batch-in\", `trigger=${batch.trigger} paths=${batch.paths.length}`);\n" + _ind + "  await scheduler.handleBatch(batch);\n" + _ind + "  traceMark(\"loop.batch-out\");\n"),
])
add_import("src/core/daemon-loop/index.ts", 'import { traceMark } from "../start-marks.js";')

# statement stats in the connection
edit("src/core/store/connection.ts", [
  ("    const changes = () => statement.run(...params).changes;\n",
   "    const changes = () => stmtTimed(sql, () => statement.run(...params).changes);\n"),
  ("    return (this.#statement(sql).get(...params) as Row | undefined) ?? null;\n",
   "    return (stmtTimed(sql, () => this.#statement(sql).get(...params)) as Row | undefined) ?? null;\n"),
  ("    return this.#statement(sql).all(...params) as Row[];\n",
   "    return stmtTimed(sql, () => this.#statement(sql).all(...params)) as Row[];\n"),
  ('      this.db.exec(savepoint === null ? "COMMIT" : `RELEASE ${savepoint}`);\n',
   '      stmtTimed(savepoint === null ? "COMMIT" : "RELEASE", () => this.db.exec(savepoint === null ? "COMMIT" : `RELEASE ${savepoint}`));\n'),
])
add_import("src/core/store/connection.ts", 'import { stmtTimed } from "../start-marks.js";')

# deferredStart's commit with statement stats (instrument.py's marks stay around it)
edit("src/core/scheduler/bootstrap.ts", [
  ("  ledger.commit({ refined: ledger.revision.number });\n  startMark(\"deferred.committed\");\n",
   "  stmtProbe.stats = new Map();\n  ledger.commit({ refined: ledger.revision.number });\n  stmtDump(\"deferred\");\n  startMark(\"deferred.committed\");\n"),
])
add_import("src/core/scheduler/bootstrap.ts", 'import { stmtDump, stmtProbe } from "../start-marks.js";')
print("instrument-sw applied" + (" (serve-first)" if serve_first else ""))
