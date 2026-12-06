// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// Replays each worktree's watch revisions against today's stored closures and
// compares two restart rules for a lane's catch-up wait (CATCHUP_QUIET_MS):
//   A (today, quiet.ts `queued`): any revision that queues a test file of the
//     lane restarts an active wait.
//   B (studied): only a "source" revision restarts it: one that reaches a test
//     file of the lane other than the test files it changed. A "leaf" revision,
//     whose reach in the lane is only its own edited test files, does not.
// A wait starts at a source revision that reaches more of the lane than its
// own test files (it leaves catch-up). Closures are today's, not each
// revision's; the catch-up queue is the union of those reaches since the wait
// began, with nothing drained (an upper bound).
// Output per B window (B lets catch-up start, A still holds it): its length,
// the queue, and how many queued files the next source revision re-keys
// (work B would run and then lose).
// Usage: node replay.mjs <store.sqlite> [since ISO] [worktree id]
import { DatabaseSync } from "node:sqlite";

const [store, sinceIso = "2026-12-04T00:00:00Z", only] = process.argv.slice(2);
const QUIET = 120_000;
const db = new DatabaseSync(store, { readOnly: true });
const NODE_TEST = new Set(["root:test:unit", "test:unit"]);
const MANUAL = new Set(["e2e"]);
const laneOf = (project) => (NODE_TEST.has(project) ? "node-test" : "vitest");

const readers = new Map(); // path -> Set(test file id)
const lanes = new Map(); // test file id -> lane
for (const row of db.prepare("select project, path, closure_paths from test_files").iterate()) {
  if (MANUAL.has(row.project)) continue;
  const id = `${row.project}\0${row.path}`;
  lanes.set(id, laneOf(row.project));
  const paths = new Set(JSON.parse(row.closure_paths));
  paths.add(row.path);
  for (const p of paths) {
    let set = readers.get(p);
    if (!set) readers.set(p, (set = new Set()));
    set.add(id);
  }
}

const since = Date.parse(sinceIso);
const worktrees = only
  ? [only]
  : db
      .prepare(
        "select worktree_id w from revisions where trigger='watch' and created_at >= ? and worktree_id <> 'b7555ac0d0f19f40' group by 1 having count(*) >= 5",
      )
      .all(since)
      .map((r) => r.w);

const fmt = (ms) => new Date(ms).toISOString().slice(11, 19);
const T = { worktrees: worktrees.length, revisions: 0, leaf: 0, source: 0, none: 0, leafRestartsOfActiveWait: 0, windows: 0, windowsS: 0, queuedInWindows: 0, rekeyedByNext: 0, windowsEndedBySource: 0, windowsEndedByA: 0 };

for (const w of worktrees) {
  const revs = db
    .prepare("select number, created_at, changes from revisions where worktree_id=? and trigger='watch' and created_at >= ? order by number")
    .all(w, since);
  for (const lane of ["vitest", "node-test"]) {
    const evs = [];
    for (const r of revs) {
      const paths = JSON.parse(r.changes).map((c) => c.path);
      const reach = new Set(paths.flatMap((p) => [...(readers.get(p) ?? [])]).filter((id) => lanes.get(id) === lane));
      if (reach.size === 0) continue;
      const own = [...reach].filter((id) => paths.some((p) => id.endsWith(`\0${p}`)));
      evs.push({ n: r.number, at: r.created_at, paths, reach, source: reach.size > own.length });
    }
    let endA = null, endB = null, queue = new Set();
    for (let i = 0; i < evs.length; i++) {
      const e = evs[i];
      if (endA !== null && e.at >= endA) { endA = null; queue = new Set(); }
      if (endB !== null && e.at >= endB) endB = null;
      if (endA !== null && !e.source) T.leafRestartsOfActiveWait++;
      if (e.source || endA !== null) endA = e.at + QUIET; // A: start, or restart an active wait
      if (e.source) endB = e.at + QUIET; // B: only a source revision starts or restarts
      if (e.source) for (const id of e.reach) queue.add(id);
      e.endA = endA; e.endB = endB;
      // Until the next lane revision: B runs catch-up from endB while A holds to endA.
      const nextAt = i + 1 < evs.length ? evs[i + 1].at : Infinity;
      if (endA !== null && endB !== null && endB < Math.min(endA, nextAt)) {
        const stop = Math.min(endA, nextAt);
        const len = (stop - endB) / 1000;
        if (!Number.isFinite(len)) continue;
        // The next source revision after the window opens, within 2 h.
        const nextSource = evs.slice(i + 1).find((x) => x.source && x.at - endB < 7_200_000);
        const hit = nextSource ? [...queue].filter((id) => nextSource.reach.has(id)).length : 0;
        T.windows++; T.windowsS += len; T.queuedInWindows += queue.size; T.rekeyedByNext += hit;
        if (stop === endA) T.windowsEndedByA++; else T.windowsEndedBySource += nextSource && nextSource.at === nextAt ? 1 : 0;
        if (only) console.log(`  ${lane}: B starts catch-up at ${fmt(endB)}, A still holds until ${fmt(stop)} (${len.toFixed(0)} s); queue <= ${queue.size}; next source revision ${nextSource ? `${nextSource.n} at ${fmt(nextSource.at)} re-keys ${hit}` : "none in 2 h"}`);
      }
    }
    if (only && lane === "vitest")
      for (const e of evs)
        console.log(`rev ${String(e.n).padStart(2)} ${fmt(e.at)} ${e.source ? "source" : "leaf  "} reach ${String(e.reach.size).padStart(4)}  A ${e.endA ? fmt(e.endA) : "-       "}  B ${e.endB ? fmt(e.endB) : "-       "}  ${e.paths.slice(0, 2).join(" ")}${e.paths.length > 2 ? " ..." : ""}`);
  }
  for (const r of revs) {
    const paths = JSON.parse(r.changes).map((c) => c.path);
    const reach = new Set(paths.flatMap((p) => [...(readers.get(p) ?? [])]));
    const own = [...reach].filter((id) => paths.some((p) => id.endsWith(`\0${p}`)));
    T.revisions++;
    if (reach.size === 0) T.none++; else if (reach.size > own.length) T.source++; else T.leaf++;
  }
}
console.log(JSON.stringify({ ...T, windowsS: Math.round(T.windowsS) }));
