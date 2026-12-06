// Throwaway probe (research high-fanout-unrun-and-remote-refusal). Read-only.
// For one worktree and a moment T (the commit), every test file the watch
// revisions before T re-keyed (today's closures plus declared inputs):
//   its last re-key before T, and whether 120 s of its own quiet passed
//   before T (a per-file wait would let its catch-up start at the key that
//   stands at T), with the seconds left before T;
//   the lane-wide waits today (120 s with no re-key of any file of the lane).
//   whether a run of it started after its last re-key and before T (runs table).
// Usage: node atcommit.mjs <store> <worktree> <T ISO>
import { DatabaseSync } from "node:sqlite";

const [store, w, tIso] = process.argv.slice(2);
const T = Date.parse(tIso);
const db = new DatabaseSync(store, { readOnly: true });
const NODE_TEST = new Set(["root:test:unit", "test:unit"]);
const laneOf = (p) => (NODE_TEST.has(p) ? "node-test" : "vitest");
const listed = new Set(db.prepare("select project, path from test_file_keys where worktree_id=? and key is not null").all(w).map((r) => `${r.project}\0${r.path}`));
const readers = new Map();
for (const row of db.prepare("select project, path, closure_paths from test_files").iterate()) {
  if (row.project === "e2e" || !listed.has(`${row.project}\0${row.path}`)) continue;
  const id = `${row.project}\0${row.path}`;
  const paths = new Set(JSON.parse(row.closure_paths));
  paths.add(row.path);
  for (const p of paths) (readers.get(p) ?? readers.set(p, new Set()).get(p)).add(id);
}
const revs = db
  .prepare("select number, created_at at, changes from revisions where worktree_id=? and trigger='watch' and created_at < ? order by number")
  .all(w, T)
  .map((r) => ({ ...r, paths: JSON.parse(r.changes).map((c) => c.path) }));
const last = new Map();
const laneTimes = { vitest: [], "node-test": [] };
for (const r of revs) {
  const lanes = new Set();
  for (const p of r.paths) for (const id of readers.get(p) ?? []) { last.set(id, r.at); lanes.add(laneOf(id.split("\0")[0])); }
  for (const l of lanes) laneTimes[l].push(r.at);
}
const fmt = (ms) => new Date(ms).toISOString().slice(11, 19);
for (const [lane, ts] of Object.entries(laneTimes)) {
  const open = [];
  for (let i = 0; i < ts.length; i++) {
    const nxt = i + 1 < ts.length ? ts[i + 1] : T;
    if (nxt - ts[i] > 120_000) open.push(`${fmt(ts[i] + 120_000)}..${fmt(nxt)} (${Math.round((nxt - ts[i] - 120_000) / 1000)} s)`);
  }
  console.log(`${lane}: lane-wide catch-up wait ended before T only in: ${open.join(", ") || "never"}`);
}
// Runs that started after each file's last re-key and before T.
const ran = new Map();
for (const r of db.prepare("select started_at, test_files from runs where worktree_id=? and started_at < ?").iterate(w, T))
  for (const f of JSON.parse(r.test_files)) {
    const id = `${f.project}\0${f.path}`;
    ran.set(id, Math.max(ran.get(id) ?? 0, r.started_at));
  }
const by = {};
for (const [id, at] of last) {
  const p = id.split("\0")[0];
  const b = (by[p] ??= { affected: 0, ranAfterLastRekey: 0, perFileEligible: 0, perFileEligibleNotRun: 0, secondsLeft: [] });
  b.affected++;
  const didRun = (ran.get(id) ?? 0) >= at;
  if (didRun) b.ranAfterLastRekey++;
  if (at + 120_000 < T) {
    b.perFileEligible++;
    if (!didRun) { b.perFileEligibleNotRun++; b.secondsLeft.push(Math.round((T - at - 120_000) / 1000)); }
  }
}
for (const [p, b] of Object.entries(by)) {
  const s = b.secondsLeft.sort((x, y) => x - y);
  const med = s.length ? s[Math.floor(s.length / 2)] : null;
  console.log(`${p.padEnd(15)} affected ${String(b.affected).padStart(4)}  ran after last re-key ${String(b.ranAfterLastRekey).padStart(4)}  per-file wait over before T ${String(b.perFileEligible).padStart(4)} (not run: ${b.perFileEligibleNotRun}, median ${med} s before T)`);
}
// Seconds before T at which the per-file eligible, not-run files became eligible, as a histogram.
const all = Object.values(by).flatMap((b) => b.secondsLeft);
const bins = [60, 120, 300, 600, 1200, Infinity];
console.log("per-file eligible, not run, seconds before T:", bins.map((x, i) => `${i ? bins[i - 1] : 0}-${x}: ${all.filter((s) => s >= (i ? bins[i - 1] : 0) && s < x).length}`).join(", "));
