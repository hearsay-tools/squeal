// Throwaway: read-only check that nothing ran in a proof store, and the
// runtime-file conflict reasons in each worktree's applied record.
// node ran.mjs <store.sqlite>
import { DatabaseSync } from "node:sqlite";
const db = new DatabaseSync(process.argv[2], { readOnly: true });
const names = new Map(db.prepare("select id, root from worktrees").all().map((w) => [w.id, w.root.split("/").pop()]));
const out = { resultsByWriter: {}, runs: {}, runtimeConflicts: {} };
for (const r of db.prepare("select worktree_id w, count(*) n from results group by worktree_id").all())
  out.resultsByWriter[r.w.startsWith("import:") ? "import:*" : (names.get(r.w) ?? r.w)] = (out.resultsByWriter[r.w.startsWith("import:") ? "import:*" : (names.get(r.w) ?? r.w)] ?? 0) + r.n;
const cols = db.prepare("pragma table_info(runs)").all().map((c) => c.name);
const stateCol = ["state", "status", "outcome"].find((c) => cols.includes(c));
for (const r of db.prepare(`select worktree_id w, ${stateCol ?? "'?'"} s, count(*) n from runs group by 1, 2`).all())
  out.runs[`${names.get(r.w) ?? r.w}:${r.s}`] = r.n;
for (const m of db.prepare("select key, value from meta where key like '%runtime%'").all()) {
  let readers = [];
  try { readers = JSON.parse(m.value).readers ?? []; } catch {}
  const reasons = {};
  for (const r of readers) for (const c of r.conflicts ?? []) reasons[`${c.path}: ${c.reason}`] = (reasons[`${c.path}: ${c.reason}`] ?? 0) + 1;
  out.runtimeConflicts[m.key] = { readers: readers.length, reasons };
}
console.log(JSON.stringify(out, null, 1));
