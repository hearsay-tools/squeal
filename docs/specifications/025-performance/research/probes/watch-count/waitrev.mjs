// Throwaway, read-only: waits until every <path> (relative to the worktree) appears in a revision
// created at or after <sinceMs>, or <timeoutMs> passes. Prints one JSON line: per path the first
// revision, its trigger and the delay from <sinceMs>; "missing" for the rest.
// With --absent, waits the whole timeout and reports any revision that names a path (it must not).
// With --log <daemon stderr>, also reports when a watch batch first kept each path (the WCPU "kept"
// lines of patch.mjs): the watcher noticed it, whatever revision recorded it.
// Usage: node waitrev.mjs <store> <sinceMs> <timeoutMs> [--absent] [--log <file>] <path>...
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const args = process.argv.slice(2);
const [store, since, timeout] = [args[0], Number(args[1]), Number(args[2])];
const absent = args.includes("--absent");
const li = args.indexOf("--log");
const log = li < 0 ? null : args[li + 1];
const paths = args.slice(3).filter((a, i) => a !== "--absent" && a !== "--log" && (li < 0 || i + 3 !== li + 1));
const seen = new Map();
const db = new DatabaseSync(store, { readOnly: true, timeout: 2000 });
const q = db.prepare("select number, created_at, trigger, changes from revisions where created_at >= ? order by number");
const end = since + timeout;
let revs = [];
for (;;) {
  try { revs = q.all(since); } catch { /* busy: next poll */ }
  for (const r of revs) {
    const changes = JSON.parse(r.changes);
    for (const c of changes) {
      if (paths.includes(c.path) && !seen.has(c.path))
        seen.set(c.path, { rev: r.number, trigger: r.trigger, delayMs: r.created_at - since, kind: c.oldHash === null ? "add" : c.newHash === null ? "delete" : "change" });
    }
  }
  if ((!absent && seen.size === paths.length) || Date.now() > end) break;
  await new Promise((res) => setTimeout(res, 50));
}
// The watcher's batches: first "kept" time per path after since.
const kept = new Map();
if (log !== null) {
  for (const line of readFileSync(log, "utf8").split("\n")) {
    if (!line.startsWith("WCPU ")) continue;
    let j; try { j = JSON.parse(line.slice(5)); } catch { continue; }
    if (j.k !== "kept" || j.at < since) continue;
    for (const e of j.paths) { const p = typeof e === "string" ? e : e.path; if (paths.includes(p) && !kept.has(p)) kept.set(p, j.at - since); }
  }
}
const out = { since, paths: paths.length, noticed: seen.size, revisions: revs.map((r) => ({ n: r.number, t: r.trigger, at: r.created_at - since, changes: JSON.parse(r.changes).length })) };
if (log !== null) {
  const k = [...kept.values()].sort((a, b) => a - b);
  out.watch = { kept: kept.size, firstMs: k[0] ?? null, lastMs: k.at(-1) ?? null };
}
if (paths.length <= 12) out.each = Object.fromEntries(paths.map((p) => [p, { ...(seen.get(p) ?? { rev: "missing" }), keptMs: kept.get(p) ?? null }]));
else {
  const d = [...seen.values()].map((s) => s.delayMs).sort((a, b) => a - b);
  out.delayMs = d.length ? { first: d[0], median: d[d.length >> 1], last: d[d.length - 1] } : null;
  out.triggers = [...seen.values()].reduce((m, s) => ({ ...m, [s.trigger]: (m[s.trigger] ?? 0) + 1 }), {});
  out.missing = paths.filter((p) => !seen.has(p)).slice(0, 20);
}
console.log(JSON.stringify(out));
