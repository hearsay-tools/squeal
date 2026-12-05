// Throwaway: read-only summary of the proof clone's store.
// node store.mjs <store.sqlite> [<worktree root>...]
// Prints, per project: shared test_files rows, rows whose list lacks either
// deleted fixture, and per worktree root its keyed files; then the imports.
import { DatabaseSync } from "node:sqlite";

const [file, ...roots] = process.argv.slice(2);
const db = new DatabaseSync(file, { readOnly: true });
const tables = new Set(db.prepare("select name from sqlite_master where type = 'table'").all().map((r) => r.name));
const DELETED = [
  "packages/web/e2e/fixtures/appearance-action-proof.md",
  "packages/web/e2e/fixtures/settings-mounted-proof.md",
];
const out = { tables: [...tables].filter((t) => t.startsWith("import")).sort(), worktrees: [], projects: {}, imports: [] };
const writers = new Map();
for (const w of db.prepare("select id, root, daemon_version from worktrees").all()) {
  out.worktrees.push(w);
  writers.set(w.id, w.root.split("/").pop());
}
for (const row of db.prepare("select project, path, closure_paths, updated_by from test_files").all()) {
  const p = (out.projects[row.project] ??= { rows: 0, lackDeleted: 0, by: {} });
  p.rows++;
  const paths = JSON.parse(row.closure_paths);
  if (row.project === "e2e" && DELETED.some((d) => !paths.includes(d))) p.lackDeleted++;
  const by = writers.get(row.updated_by) ?? row.updated_by;
  p.by[by] = (p.by[by] ?? 0) + 1;
}
for (const w of out.worktrees) {
  const name = w.root.split("/").pop();
  if (roots.length > 0 && !roots.includes(name)) continue;
  for (const r of db
    .prepare("select project, count(*) n, sum(key is not null) keyed from test_file_keys where worktree_id = ? group by project")
    .all(w.id)) {
    const p = (out.projects[r.project] ??= { rows: 0, lackDeleted: 0, by: {} });
    p[`keys:${name}`] = `${r.keyed}/${r.n}`;
  }
}
if (tables.has("imports")) {
  out.imports = db.prepare("select * from imports").all().map((r) => {
    const o = {};
    for (const [k, v] of Object.entries(r)) o[k] = typeof v === "string" && v.length > 120 ? `${v.slice(0, 120)}…` : v;
    return o;
  });
  for (const t of out.tables) {
    out[`count:${t}`] = db.prepare(`select count(*) n from ${t}`).get().n;
  }
}
console.log(JSON.stringify(out, null, 1));
