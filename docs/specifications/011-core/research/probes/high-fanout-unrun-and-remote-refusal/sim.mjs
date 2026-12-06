// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// A one-second-step model of one lane's catch-up under two wait rules:
//   A (today): catch-up may run once 120 s pass with no re-key of any file of
//     the lane (one lane per runner; cezar's vitest projects share one).
//   C (studied): a file's catch-up may run once 120 s pass with no re-key of
//     that file.
//   E<n> (studied): A, but a wait that began n s ago ends even though
//     re-keys keep coming (a maximum wait); the next re-key after it opens
//     starts a new wait.
//   G<p> (studied): as A, but a revision starts or restarts the lane's wait
//     only when the files it re-keys in the lane are at least p% of the
//     lane's queued catch-up after it (a revision that re-keys a few files
//     of a large queue holds nothing).
//   M<n> (studied): as E<n>, but a wait the maximum ended stays ended until
//     the lane's catch-up queue is empty (re-keys meanwhile start no wait).
// Catch-up runs `rate` files per second while any is eligible (edit work and
// tiers are not modelled: an upper bound for both rules alike). Re-keys come
// from watch revisions over today's closures, restricted to the files each
// worktree lists. A run is "replaced" when a later re-key of the file comes
// before the worktree's last revision + 10 min, else it "stands".
// Usage: node sim.mjs <store> <since ISO> <rate files/s> [worktree] [T ISO: report state at T]
import { DatabaseSync } from "node:sqlite";

const [store, sinceIso, rateArg, only, tIso] = process.argv.slice(2);
const rate = Number(rateArg);
const QUIET = 120_000;
const db = new DatabaseSync(store, { readOnly: true });
const NODE_TEST = new Set(["root:test:unit", "test:unit"]);
const laneOf = (p) => (NODE_TEST.has(p) ? "node-test" : "vitest");
const closures = db.prepare("select project, path, closure_paths from test_files where project <> 'e2e'").all();
const since = Date.parse(sinceIso);
const worktrees = only
  ? [only]
  : db
      .prepare("select worktree_id w from revisions where trigger='watch' and created_at >= ? and worktree_id <> 'b7555ac0d0f19f40' group by 1 having count(*) >= 5")
      .all(since)
      .map((r) => r.w);

const RULES = ["A", "C", "E300", "E600", "M300", "M600", "G10", "G25"];
const total = Object.fromEntries(RULES.map((r) => [r, { runs: 0, replaced: 0, unrunAtT: 0 }]));
for (const w of worktrees) {
  const listed = new Set(db.prepare("select project, path from test_file_keys where worktree_id=? and key is not null").all(w).map((r) => `${r.project}\0${r.path}`));
  const readers = new Map();
  for (const row of closures) {
    const id = `${row.project}\0${row.path}`;
    if (!listed.has(id)) continue;
    const paths = new Set(JSON.parse(row.closure_paths));
    paths.add(row.path);
    for (const p of paths) (readers.get(p) ?? readers.set(p, new Set()).get(p)).add(id);
  }
  const revs = db
    .prepare("select created_at at, changes from revisions where worktree_id=? and trigger='watch' and created_at >= ? order by number")
    .all(w, since)
    .map((r) => ({ at: r.at, reach: new Set(JSON.parse(r.changes).flatMap((c) => [...(readers.get(c.path) ?? [])])) }));
  if (revs.length === 0) continue;
  const end = revs.at(-1).at + 600_000;
  const T = tIso ? Date.parse(tIso) : null;
  for (const rule of RULES) {
    const max = /^[EM]/.test(rule) ? Number(rule.slice(1)) * 1000 : Infinity;
    for (const lane of ["vitest", "node-test"]) {
      const lastKey = new Map(); // file -> time of its last re-key
      const pending = new Map(); // file -> re-key time awaiting a run
      const ranAt = []; // [file, re-key time it ran at]
      let laneLast = -Infinity;
      let held = false; // the lane's wait is on
      let waitStart = null; // when the current wait began (E's maximum counts from it)
      let draining = false; // M: the maximum ended the wait; no new wait until the queue drains
      let ri = 0;
      let budget = 0;
      let atT = null;
      for (let t = revs[0].at; t <= end; t += 1000) {
        while (ri < revs.length && revs[ri].at <= t) {
          let any = false;
          let count = 0;
          for (const id of revs[ri].reach) {
            if (laneOf(id.split("\0")[0]) !== lane) continue;
            any = true;
            count++;
            lastKey.set(id, revs[ri].at);
            pending.set(id, revs[ri].at);
          }
          if (any && rule.startsWith("G") && count * 100 < Number(rule.slice(1)) * pending.size) any = false;
          if (any) {
            laneLast = revs[ri].at;
            if (!held && !draining) { held = true; waitStart = revs[ri].at; }
          }
          ri++;
        }
        if (T !== null && atT === null && t >= T) atT = pending.size;
        if (held && t - laneLast >= QUIET) held = false;
        if (held && t - waitStart >= max) { held = false; draining = rule.startsWith("M"); }
        if (draining && pending.size === 0) draining = false;
        const laneOpen = !held;
        budget += rate;
        for (const [id, k] of pending) {
          if (budget < 1) break;
          const ok = rule === "C" ? t - k >= QUIET : laneOpen;
          if (!ok) continue;
          pending.delete(id);
          ranAt.push([id, k]);
          budget -= 1;
        }
        budget = Math.min(budget, rate); // no banking of idle capacity
      }
      for (const [id, k] of ranAt) {
        total[rule].runs++;
        if (lastKey.get(id) > k) total[rule].replaced++;
      }
      if (T !== null && lane === "vitest") total[rule].unrunAtT += atT;
    }
  }
}
console.log(JSON.stringify({ rate, worktrees: worktrees.length, ...total }));
