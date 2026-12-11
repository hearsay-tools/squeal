#!/usr/bin/env python3
"""Throwaway (restart-profile-0.1.800; copied from ../restart-profile-wave18, with 0.1.800's changed anchors as
alternatives and the row 025-58/025-65 marks it adds: the start reconciliation, the listing table's check, the touch
deletion, the late walk of touched lists): inserts the temporary start marks into a Squeal checkout and writes
src/core/start-marks.ts. Run from the checkout root. Each anchor must match exactly once.
Copied from ../restart-profile/instrument.py; the ledger key-row write takes either anchor: 0.1.784 writes
every row, the candidate (row 025-51) writes only `changedRows`, and the mark counts what each writes."""
import re, sys

START_MARKS = r'''import { performance } from "node:perf_hooks";
import { writeSync } from "node:fs";

/*
 * TEMPORARY probe instrumentation (research restart-profile, spec 025): not product code.
 * With SQUEAL_START_MARKS=1, one line per mark to stdout (the daemon log):
 * `start-mark <label> t=<ms since process start> cpu=<process CPU ms> elu=<event-loop utilization since last mark> hr=<monotonic us, the CPU profile's clock>`.
 */
const on = process.env.SQUEAL_START_MARKS === "1";
let lastElu = performance.eventLoopUtilization();

export function startMark(label: string, extra = ""): void {
  if (!on) return;
  const t = performance.now();
  const c = process.cpuUsage();
  const elu = performance.eventLoopUtilization(lastElu);
  lastElu = performance.eventLoopUtilization();
  writeSync(
    1,
    `start-mark ${label} t=${t.toFixed(1)} cpu=${((c.user + c.system) / 1000).toFixed(1)} elu=${elu.utilization.toFixed(2)} hr=${process.hrtime.bigint() / 1000n}${extra === "" ? "" : ` ${extra}`}\n`,
  );
}

export function startMarksOn(): boolean {
  return on;
}
'''

def edit(path, pairs, imp):
    s = open(path).read()
    for pair in pairs:
        alts = pair if isinstance(pair, list) else [pair]
        for anchor, new in alts:
            if s.count(anchor) == 1:
                s = s.replace(anchor, new)
                break
        else:
            sys.exit(f"{path}: no alternative found once: {alts[0][0][:70]!r}")
    # import after the first import line
    i = s.index("\nimport ")
    s = s[: i + 1] + imp + "\n" + s[i + 1 :]
    open(path, "w").write(s)

M = lambda l, x="": f'startMark("{l}"{", " + x if x else ""});'

# Wave 18 (row 025-52, 0.1.793): the daemon awaits loop.watching(), not loop.start(); the start pass and
# the scan mark settle later. Mark both. 0.1.790 keeps `await loop.start()`.
_d = open("src/core/daemon/daemon.ts").read()
if "      await loop.start();\n" in _d:
    LOOP_STARTED = [("      await loop.start();\n", "      await loop.start();\n      " + M("run.loop-started") + "\n")]
else:
    LOOP_STARTED = [
        ("      await loop.watching();\n", "      await loop.watching();\n      " + M("run.loop-started") + "\n"),
        ("      this.#startPass = started.then(\n        () => {\n          this.#startPassIn = true;\n",
         "      this.#startPass = started.then(\n        () => {\n          " + M("run.start-pass-in") + "\n          this.#startPassIn = true;\n"),
        ("          if (!stopping()) markScanned(store, worktreeId, this.#startedAt, head);\n        },\n        within(DAEMON_START_BUSY_TIMEOUT_MS, () => this.#exit !== null),\n      );\n",
         "          if (!stopping()) markScanned(store, worktreeId, this.#startedAt, head);\n        },\n        within(DAEMON_START_BUSY_TIMEOUT_MS, () => this.#exit !== null),\n      );\n      " + M("run.scan-mark-written") + "\n"),
    ]

edit("src/core/daemon/daemon.ts", [
  ("  const now = options.now ?? Date.now;\n  const desk = prepareFrontDesk();",
   "  " + M("daemon.enter") + "\n  const now = options.now ?? Date.now;\n  const desk = prepareFrontDesk();"),
  ('  pauseAt("store-open");\n', '  pauseAt("store-open");\n  ' + M("daemon.store-open") + "\n"),
  ("  return daemon.start(desk);\n}", "  " + M("daemon.constructed") + "\n  return daemon.start(desk);\n}"),
  ("      this.#desk = await this.#openDesk(desk);\n", "      this.#desk = await this.#openDesk(desk);\n      " + M("daemon.desk-open") + "\n"),
  ("    this.#claimCommitWorktree();\n    this.#pruneRemoteMachines();\n",
   "    " + M("daemon.registered") + "\n    this.#claimCommitWorktree();\n    this.#pruneRemoteMachines();\n"),
  ("    this.#starting = this.#commitStart === null ? this.#run() : this.#commitStart.start();",
   "    " + M("daemon.policy-loaded") + "\n    this.#starting = this.#commitStart === null ? this.#run() : this.#commitStart.start();"),
  ("    const { root, worktreeId, store, commonDir } = this.opened;\n    try {\n      const [\n        { createDaemonLoop },",
   "    const { root, worktreeId, store, commonDir } = this.opened;\n    " + M("run.enter") + "\n    try {\n      const [\n        { createDaemonLoop },"),
  ("      const runners = assembleRunners(this.#assemblyHost());\n",
   "      " + M("run.imports") + "\n      const runners = assembleRunners(this.#assemblyHost());\n"),
  ("      const { loop: forLoop, provider } = await runners.opened;\n",
   "      const { loop: forLoop, provider } = await runners.opened;\n      " + M("run.runners-opened") + "\n"),
  ("      const format = await readObjectFormat(root);\n      // Row 015-45",
   "      const format = await readObjectFormat(root);\n      " + M("run.object-format") + "\n      // Row 015-45"),
  ("      this.#code = code;\n", "      this.#code = code;\n      " + M("run.code-pass") + "\n"),
  ("      this.#loop = loop;\n      // Row 018-28", "      " + M("run.loop-created") + "\n      this.#loop = loop;\n      // Row 018-28"),
  *(LOOP_STARTED),
  ("      if (this.#exit !== null) this.#shared.close();\n", "      if (this.#exit !== null) this.#shared.close();\n      " + M("run.shared-created") + "\n"),
  ("      code.nudge();\n      lint();\n", "      code.nudge();\n      lint();\n      " + M("run.nudged") + "\n"),
  ("      const head = await gitHead(root).catch(() => null);\n", "      const head = await gitHead(root).catch(() => null);\n      " + M("run.git-head") + "\n"),
  ("      setBusyTimeout(store, DAEMON_BUSY_TIMEOUT_MS);\n      // Idle counts", "      setBusyTimeout(store, DAEMON_BUSY_TIMEOUT_MS);\n      " + M("run.scan-marked") + "\n      // Idle counts"),
  ("      this.#log(`serving ${root} on ${this.#socketPath}`);", "      " + M("run.serving") + "\n      this.#log(`serving ${root} on ${this.#socketPath}`);"),
], 'import { startMark } from "../start-marks.js";')

edit("src/core/scheduler/scheduler.ts", [
  ('      if (this.#context) throw new Error("squeal scheduler: started twice");\n',
   '      if (this.#context) throw new Error("squeal scheduler: started twice");\n      ' + M("sched.lock") + "\n"),
  ("      const ledger = new Ledger(context);\n      // Spec 019 D5 step 1", "      " + M("sched.keys-made") + "\n      const ledger = new Ledger(context);\n      // Spec 019 D5 step 1"),
  ("      this.#commandHold.check();\n      this.#waitChanges", "      this.#commandHold.check();\n      " + M("sched.hold-checked") + "\n      this.#waitChanges"),
  ("      this.#waitChanges = await scan(context, ledger, options.resumesRest === true);\n",
   "      this.#waitChanges = await scan(context, ledger, options.resumesRest === true);\n      " + M("sched.scanned") + "\n"),
  ("      this.#awaitingInstall = missing !== null;\n      if (missing !== null) startWaiting",
   "      this.#awaitingInstall = missing !== null;\n      " + M("sched.missing-install") + "\n      if (missing !== null) startWaiting"),
  ('      else await this.#runnerWake.inTurn({ kind: "start" }, { context, ledger });\n',
   '      else await this.#runnerWake.inTurn({ kind: "start" }, { context, ledger });\n      ' + M("sched.start-turn") + "\n"),
  ('      this.#context = context;\n    }, "starting the scheduler");\n',
   '      this.#context = context;\n    }, "starting the scheduler");\n    ' + M("sched.done") + "\n"),
  ("    this.#takeOwedRecoveries();\n  }\n\n  dormantListingSettled", "    this.#takeOwedRecoveries();\n    " + M("sched.pumped") + "\n  }\n\n  dormantListingSettled"),
], 'import { startMark } from "../start-marks.js";')

edit("src/core/scheduler/bootstrap.ts", [
  ("  const started = await keys.bootstrap(context.head);\n", "  const started = await keys.bootstrap(context.head);\n  " + M("scan.keys-bootstrap") + "\n"),
  [("  await readEnvironments(context, failures, bound);\n  const listed", "  await readEnvironments(context, failures, bound);\n  " + M("baseline.environments") + "\n  const listed"),
   ("  await readEnvironments(context, failures, bound, writes);\n  const listing", "  await readEnvironments(context, failures, bound, writes);\n  " + M("baseline.environments") + "\n  const listing")],
  ("  ledger.listingFailed = listed === null;\n", "  ledger.listingFailed = listed === null;\n  " + M("baseline.listed", "`files=${listed?.length ?? -1}`") + "\n"),
  ("  const fromStore = new Set<string>();\n", "  " + M("baseline.known") + "\n  const fromStore = new Set<string>();\n"),
  ("    const proven = record !== null && trust(ref, record.closure.paths) === null;\n",
   "    const proven = record !== null && trust(ref, record.closure.paths) === null;\n    if (!proven || keys.runtimeSelected(ref)) __why.push(`${ref.path}:${record === null ? \"no-record\" : keys.runtimeSelected(ref) ? \"runtime-selected\" : trust(ref, record.closure.paths)}`);\n"),
  ("  const fromStore = new Set<string>();\n  const unresolved",
   "  const __why: string[] = [];\n  const fromStore = new Set<string>();\n  const unresolved"),
  [(f"  await resolveClosures(context, unresolved, failures, bound{w});\n", "  " + M("baseline.closures-set", "`unresolved=${unresolved.length} why=${__why.join(\",\")}`") + f"\n  await resolveClosures(context, unresolved, failures, bound{w});\n  " + M("baseline.unresolved-walked") + "\n") for w in ("", ", writes")],
  ("  const checkpointId = randomUUID();\n", "  " + M("baseline.reconciled") + "\n  const checkpointId = randomUUID();\n"),
  ("  const first = lookup(refs);\n", "  const first = lookup(refs);\n  " + M("baseline.lookup", "`first=${first.length} files=${first.map((f) => f.ref.path).join(\",\")}`") + "\n"),
  [(f"  await resolveClosures(context, unprovenWalks(context, recheck), failures, bound{w});\n",
   "  const __walk = unprovenWalks(context, recheck);\n  " + M("baseline.commit-first", "`recheck=${recheck.length} walk=${__walk.length} files=${recheck.map((f) => f.ref.path).join(\",\")}`") + f"\n  await resolveClosures(context, __walk, failures, bound{w});\n  " + M("baseline.unproven-walked") + "\n") for w in ("", ", writes")],
  ("  const handed = handover(context, ledger, previousKeys, open);\n", "  " + M("baseline.misses-read", "`misses=${misses.length}`") + "\n  const handed = handover(context, ledger, previousKeys, open);\n"),
  ("  const queued = misses.filter((file) => {\n", "  " + M("baseline.reach") + "\n  const queued = misses.filter((file) => {\n"),
  ("  await commitLast(ledger, { refined: number }, retry);\n", "  " + M("baseline.queued") + "\n  await commitLast(ledger, { refined: number }, retry);\n  " + M("baseline.commit-last") + "\n"),
  ("    if (!persisted.has(text)) context.note(text);\n  }\n}", "    if (!persisted.has(text)) context.note(text);\n  }\n  " + M("baseline.done") + "\n}"),
  ("  const known = knownChecks(context, ledger);\n  const rows = store.testFileKeys.list(worktreeId);\n",
   "  " + M("deferred.enter") + "\n  const known = knownChecks(context, ledger);\n  " + M("deferred.known", "`checks=${known.size}`") + "\n  const rows = store.testFileKeys.list(worktreeId);\n  " + M("deferred.rows", "`rows=${rows.length}`") + "\n"),
  ("  ledger.commit({ refined: ledger.revision.number });\n}", "  " + M("deferred.restored") + "\n  ledger.commit({ refined: ledger.revision.number });\n  " + M("deferred.committed") + "\n}"),
  ("  await keys.setEnvironments(listing.environments);\n  const known = knownChecks(context, ledger);\n  const trust",
   "  " + M("dormant.enter") + "\n  await keys.setEnvironments(listing.environments);\n  " + M("dormant.environments") + "\n  const known = knownChecks(context, ledger);\n  " + M("dormant.known") + "\n  const trust"),
  ("  retireUnlistedOf(ledger, listing, known);\n  await keys.trackUntracked();\n",
   "  " + M("dormant.keyed", "`files=${listing.testFiles.length}`") + "\n  retireUnlistedOf(ledger, listing, known);\n  " + M("dormant.retired") + "\n  await keys.trackUntracked();\n  " + M("dormant.untracked") + "\n"),
  [("  recordOmittedTestFiles(store, worktreeId, listing.omitted);\n  const heldFails", "  " + M("dormant.reconciled") + "\n  recordOmittedTestFiles(store, worktreeId, listing.omitted);\n  const heldFails"),
   ("  unkeyTouched(keys, listing.testFiles);\n", "  " + M("dormant.reconciled", "`touched=${keys.startTouched.size}`") + "\n  unkeyTouched(keys, listing.testFiles);\n  " + M("dormant.unkeyed") + "\n")],
  ("  const back = keys.settleTentative(", "  " + M("dormant.settled", "`misses=${misses.length} files=${misses.map((f) => f.ref.path).join(\",\")}`") + "\n  const back = keys.settleTentative("),
  [("  // In slices, as the baseline's (row 025-10); a busy store leaves it owed to the next commit (011-126).\n  try {",
   "  " + M("dormant.tentative") + "\n  // In slices, as the baseline's (row 025-10); a busy store leaves it owed to the next commit (011-126).\n  try {"),
   ("  // In slices, as the baseline's (row 025-10). Row 011-498:", "  " + M("dormant.tentative") + "\n  // In slices, as the baseline's (row 025-10). Row 011-498:")],
  ("  return {\n    heldFail: heldFails.size > 0,", "  " + M("dormant.committed") + "\n  return {\n    heldFail: heldFails.size > 0,"),
], 'import { startMark } from "../start-marks.js";')

# Ledger #write: per-part timings and counts.
p = "src/core/scheduler/ledger.ts"
s = open(p).read()
def once(a, b):
    global s
    if s.count(a) != 1: sys.exit(f"{p}: {a[:60]!r} x{s.count(a)}")
    s = s.replace(a, b)
once("    const { store, sink, worktreeId } = this.context;\n    const revision = this.revision.number;\n    const rows: TestFileKeyRecord[] = [];\n",
     "    const { store, sink, worktreeId } = this.context;\n    const revision = this.revision.number;\n    const rows: TestFileKeyRecord[] = [];\n    const __t0 = performance.now();\n    const __parts: string[] = [];\n    const __lap = (name: string, from: number) => __parts.push(`${name}=${(performance.now() - from).toFixed(0)}`);\n")
once("    store.transaction(() => {\n      // Before this ledger's first row",
     "    " + M("ledger.write-begin", "`rows=${rows.length} removed=${removed.length} rekeyed=${rekeyed.length} applied=${applied.reduce((n, a) => n + a.results.length, 0)} unknown=${unknown.length} unknownFiles=${unknownFiles.length} retired=${retired.length} setups=${setups.length} ahead=${ahead} refined=${options.refined ?? \"-\"} prep=${(performance.now() - __t0).toFixed(0)}`") + "\n    const __tx = performance.now();\n    let __l = performance.now();\n    store.transaction(() => {\n      // Before this ledger's first row")
A784 = "      if (rows.length > 0) store.testFileKeys.upsertMany(rows);\n"
A785 = "      const changed = changedRows(store, worktreeId, rows);\n      if (changed.length > 0) store.testFileKeys.upsertMany(changed);\n"
if s.count(A785) == 1:
    once(A785, "      __lap(\"adopt\", __l); __l = performance.now();\n" + A785 + "      __parts.push(`keyRowsWritten=${changed.length}`);\n      __lap(\"upsertKeys\", __l); __l = performance.now();\n")
else:
    once(A784, "      __lap(\"adopt\", __l); __l = performance.now();\n" + A784 + "      __parts.push(`keyRowsWritten=${rows.length}`);\n      __lap(\"upsertKeys\", __l); __l = performance.now();\n")
once("      const removedIds = removed.map(testFileId);\n      recordRekeyed(", "      __lap(\"runtimeApps\", __l); __l = performance.now();\n      const removedIds = removed.map(testFileId);\n      recordRekeyed(")
once("      if (ahead !== null) holdPending(store, worktreeId, ahead);\n", "      __lap(\"rekeyedMoves\", __l); __l = performance.now();\n      if (ahead !== null) holdPending(store, worktreeId, ahead);\n")
once("      if (retired.length > 0) sink.retire(worktreeId, retired);\n", "      __lap(\"applyUnknown\", __l); __l = performance.now();\n      if (retired.length > 0) sink.retire(worktreeId, retired);\n")
once("      for (const outcome of setups) sink.setupOutcome(worktreeId, revision, outcome);\n", "      for (const outcome of setups) sink.setupOutcome(worktreeId, revision, outcome);\n      __lap(\"retireRunnersSetups\", __l); __l = performance.now();\n")
once("      if (options.refined !== undefined) {\n        recordRefinedApplied(store, worktreeId, options.refined);\n      }\n    });\n    this.#adopted = true;\n",
     "      __lap(\"refresh\", __l); __l = performance.now();\n      if (options.refined !== undefined) {\n        recordRefinedApplied(store, worktreeId, options.refined);\n      }\n    });\n    __lap(\"tail+commit\", __l);\n    " + M("ledger.write-end", "`tx=${(performance.now() - __tx).toFixed(0)} ${__parts.join(\" \")}`") + "\n    this.#adopted = true;\n")
i = s.index("\nimport ")
s = s[: i + 1] + 'import { startMark } from "../start-marks.js";\n' + s[i + 1 :]
open(p, "w").write(s)
open("src/core/start-marks.ts", "w").write(START_MARKS)

_b = open("src/core/scheduler/bootstrap.ts").read()
if "walkTouchedLate(context, refs" in _b:
    edit("src/core/scheduler/bootstrap.ts", [
      ("  await walkTouchedLate(context, refs, touchedBefore, fromStore, failures, bound, writes);\n",
       "  " + M("baseline.runtime-reconciled", "`touched=${keys.startTouched.size}`") + "\n  await walkTouchedLate(context, refs, touchedBefore, fromStore, failures, bound, writes);\n  " + M("baseline.touched-late") + "\n"),
      ("  for (const ref of again) {\n    fromStore.delete(testFileId(ref));\n",
       "  " + M("baseline.touched-again", "`late=${late.size} again=${again.length} files=${again.map((r) => r.path).join(\",\")}`") + "\n  for (const ref of again) {\n    fromStore.delete(testFileId(ref));\n"),
    ], "")
    edit("src/core/scheduler/keying.ts", [
      ("    const diff = await diffBatch(batch, this.cache, hasher);\n    const touched = touchedUnchanged(diff, this.cache);\n",
       "    " + M("keys.reconcile-enter", "`trigger=${batch.trigger} paths=${batch.paths.length}`") + "\n    const diff = await diffBatch(batch, this.cache, hasher);\n    const touched = touchedUnchanged(diff, this.cache);\n    " + M("keys.reconcile-diffed", "`changes=${diff.changes.length} touched=${touched.length} files=${touched.slice(0, 20).join(\",\")}`") + "\n"),
      ("    for (const path of forgotten) this.startTouched.add(path);\n",
       "    " + M("keys.reconcile-committed", "`forgotten=${forgotten.length}`") + "\n    for (const path of forgotten) this.startTouched.add(path);\n"),
    ], 'import { startMark } from "../start-marks.js";')
    edit("src/core/scheduler/listing-view.ts", [
      ("    this.#checked = true;\n    const records = this.#load();\n",
       "    this.#checked = true;\n    " + M("listings.check-enter") + "\n    const records = this.#load();\n    " + M("listings.loaded", "`records=${records.size} listed=${[...records.values()].filter((r) => r.listed).length} pending=${[...records.values()].filter((r) => r.identity === null).length}`") + "\n"),
      ("    const conn = listingConnection(this.options.store);\n    if (conn !== undefined) writeListingViews(conn, this.options.worktreeId, writes, at);\n    return [...touched];\n",
       "    " + M("listings.read", "`moved=${moved.length} touched=${touched.size} writes=${writes.length} movedPaths=${moved.slice(0, 20).join(\",\")}`") + "\n    const conn = listingConnection(this.options.store);\n    if (conn !== undefined) writeListingViews(conn, this.options.worktreeId, writes, at);\n    " + M("listings.written") + "\n    return [...touched];\n"),
      ("  const paths = [...all];\n  forgetListsNaming(store, paths, worktreeId);\n  return paths;\n",
       "  const paths = [...all];\n  " + M("listings.forget-enter", "`paths=${paths.length} given=${touched.length}`") + "\n  const __gone = forgetListsNaming(store, paths, worktreeId);\n  " + M("listings.forget-done", "`forgot=${__gone.length} files=${__gone.slice(0, 30).map((r) => r.path).join(\",\")}`") + "\n  return paths;\n"),
    ], 'import { startMark } from "../start-marks.js";')
print("instrumented")
