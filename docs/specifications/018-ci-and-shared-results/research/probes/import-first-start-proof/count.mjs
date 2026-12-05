// Throwaway: per-project counts for one worktree of the proof clone, read-only.
// node count.mjs <store.sqlite> <worktree root basename> [<status --full --json file>]
// exported: files in the import(s); keyed: files the worktree holds a key for;
// current: test files whose every known state in this worktree is current,
// with at least one (no test ran in the clone, so each comes from the import);
// sameKey: exported files whose key here equals a key some import row holds.
// With a status file, the per-project counts are checked against its
// `testFileCounts.current` and its imports' `currentFiles`.
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const [file, name, statusFile] = process.argv.slice(2);
const db = new DatabaseSync(file, { readOnly: true });
const worktree = db.prepare("select id, daemon_version from worktrees").all().find((w) =>
  db.prepare("select root from worktrees where id = ?").get(w.id).root.endsWith(`/${name}`),
);
if (worktree === undefined) throw new Error(`no worktree ${name}`);
const id = worktree.id;
const by = {};
const at = (project) => (by[project] ??= { exported: 0, listed: 0, keyed: 0, sameKey: 0, current: 0 });
const exported = new Map();
for (const r of db.prepare("select distinct project, path, key from import_files").all()) {
  const k = `${r.project}\0${r.path}`;
  if (!exported.has(k)) {
    exported.set(k, new Set());
    at(r.project).exported++;
  }
  exported.get(k).add(r.key);
}
const keys = new Map();
for (const r of db.prepare("select project, path, key from test_file_keys where worktree_id = ?").all(id)) {
  at(r.project).listed++;
  if (r.key !== null) at(r.project).keyed++;
  keys.set(`${r.project}\0${r.path}`, r.key);
  if (r.key !== null && exported.get(`${r.project}\0${r.path}`)?.has(r.key)) at(r.project).sameKey++;
}
const states = db
  .prepare(
    `select c.project, c.test_path path, count(*) n, sum(s.validity = 'current') cur
     from known_states s join checks c on c.id = s.check_id
     where s.worktree_id = ? group by c.project, c.test_path`,
  )
  .all(id);
for (const r of states) if (r.n > 0 && r.cur === r.n && keys.has(`${r.project}\0${r.path}`)) at(r.project).current++;
const total = Object.values(by).reduce((s, p) => s + p.current, 0);
const out = { worktree: name, id, daemonVersion: worktree.daemon_version, byProject: by, current: total };
if (statusFile !== undefined) {
  const status = JSON.parse(readFileSync(statusFile, "utf8"));
  out.status = {
    testFileCounts: status.testFileCounts,
    imports: status.imports.map((i) => ({ importId: i.importId, currentFiles: i.currentFiles, notCurrent: i.notCurrent })),
  };
}
console.log(JSON.stringify(out, null, 1));
