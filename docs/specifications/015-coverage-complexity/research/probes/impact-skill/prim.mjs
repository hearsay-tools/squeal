// Throwaway probe (row 015-133): the cost floor of deterministic impact facts
// and one counterfactual edge cut, read with plain node:sqlite from a COPIED
// store, without the product's per-pair classification. Usage:
//   node prim.mjs <copy common dir> <worktree id> [cut-from] [cut-to]
// Prints one JSON line of phase timings and totals.
import { DatabaseSync } from "node:sqlite";
import { inflateRawSync } from "node:zlib";
import { loadavg } from "node:os";

const [common, wt, cutFrom, cutTo] = process.argv.slice(2);
if (!common.startsWith("/tmp/")) throw new Error("copies only");
const load1 = loadavg()[0];
const t = [performance.now()];
const lap = () => { t.push(performance.now()); return Math.round(t.at(-1) - t.at(-2)); };
const db = new DatabaseSync(`${common}/squeal/store.sqlite`, { readOnly: true });
db.exec("BEGIN");
const ms = {};
const keys = db.prepare("SELECT project, path, key FROM test_file_keys WHERE worktree_id = ? AND key IS NOT NULL").all(wt);
ms.keys = lap();
const dur = db.prepare("SELECT c.kind AS kind, r.duration_ms AS d FROM results r JOIN checks c ON c.id = r.check_id WHERE r.key = ?");
const newestDur = db.prepare("SELECT r.duration_ms AS d FROM checks c JOIN results r ON r.check_id = c.id WHERE c.project = ? AND c.test_path = ? AND c.kind = 'file' ORDER BY r.recorded_at DESC LIMIT 1");
const closureRow = db.prepare("SELECT closure_paths FROM test_files WHERE project = ? AND path = ?");
const walkAt = db.prepare("SELECT environment, imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?");
const walkNewest = db.prepare("SELECT environment, imports FROM test_file_imports WHERE project = ? AND path = ? ORDER BY recorded_at DESC LIMIT 1");
const envRow = db.prepare("SELECT files, roots, imports FROM environment_walks WHERE project = ? AND environment = ?");
const decode = (b) => new Map(JSON.parse(inflateRawSync(b).toString("utf8")).map(([p, s, d]) => [p, [...s, ...d]]));
const tests = [];
for (const k of keys) {
  let f = 0, s = 0;
  for (const r of dur.all(k.key)) r.kind === "file" ? (f = Math.max(f, r.d)) : (s += r.d);
  let ms_ = Math.max(f, s);
  if (ms_ === 0) ms_ = newestDur.get(k.project, k.path)?.d ?? 0;
  const c = closureRow.get(k.project, k.path);
  tests.push({ ...k, seconds: ms_ / 1000, closure: c === undefined ? [] : JSON.parse(c.closure_paths) });
}
ms.durations = lap();
const envs = new Map();
let stale = 0;
for (const x of tests) {
  let row = walkAt.get(x.project, x.path, x.key);
  if (row === undefined) { row = walkNewest.get(x.project, x.path); if (row !== undefined) stale++; }
  if (row === undefined) continue;
  x.imports = decode(row.imports);
  const id = `${x.project}\0${row.environment}`;
  if (!envs.has(id)) {
    const e = envRow.get(x.project, row.environment);
    envs.set(id, e === undefined ? null : { files: JSON.parse(e.files), roots: JSON.parse(e.roots), imports: decode(e.imports) });
  }
  x.env = envs.get(id);
}
ms.walks = lap();
const edits = db.prepare(`SELECT created_at, changes FROM (SELECT created_at, changes, trigger, head, lag(head) OVER w AS hb, lag(number) OVER w AS nb FROM revisions WINDOW w AS (PARTITION BY worktree_id ORDER BY number)) WHERE trigger = 'watch' AND nb IS NOT NULL AND head IS hb`).all().map((r) => [...new Set(JSON.parse(r.changes).map((c) => c.path))]);
ms.edits = lap();
db.exec("COMMIT");
const bfs = (imports, starts, cut) => {
  const seen = new Set(starts); let fr = [...starts];
  while (fr.length) { const nx = []; for (const a of fr) for (const b of imports.get(a) ?? []) if (!seen.has(b) && !cut(a, b)) { seen.add(b); nx.push(b); } fr = nx; }
  return seen;
};
const none = () => false;
const byPath = new Map();
for (const [i, x] of tests.entries()) {
  if (!x.imports) continue;
  x.reach = bfs(x.imports, [x.path], none);
  for (const f of x.env?.files ?? []) x.reach.add(f);
  x.imported = new Set(x.reach);
  for (const f of x.closure) x.reach.add(f);
  for (const p of x.reach) (byPath.get(p) ?? byPath.set(p, []).get(p)).push(i);
}
ms.reachIndex = lap();
let rerun = 0;
const perEdit = edits.map((paths) => { const s = new Set(); for (const p of paths) for (const i of byPath.get(p) ?? []) s.add(i); for (const i of s) rerun += tests[i].seconds; return s; });
ms.rerun = lap();
let saved = null;
if (cutFrom !== undefined) {
  const cut = (a, b) => a === cutFrom && (cutTo === undefined || b === cutTo);
  saved = 0;
  for (const [i, x] of tests.entries()) {
    if (!x.reach?.has(cutFrom)) continue;
    const r2 = bfs(x.imports, [x.path], cut);
    for (const f of x.env?.files ?? []) r2.add(f);
    for (const f of x.closure) if (!x.imported.has(f)) r2.add(f);
    for (const [e, set] of perEdit.entries()) if (set.has(i) && !edits[e].some((p) => r2.has(p))) saved += x.seconds;
  }
  ms.cut = lap();
}
console.log(JSON.stringify({ load1, tests: tests.length, walked: tests.filter((x) => x.imports).length, stale, edits: edits.length, rerun: Math.round(rerun), saved: saved === null ? null : Math.round(saved), totalMs: Math.round(t.at(-1) - t[0]), ms }));
