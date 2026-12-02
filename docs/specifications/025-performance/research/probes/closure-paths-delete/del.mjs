// Times the closure-paths prune of src/core/store/import-edges.ts (pruneClosurePathsAfterWalk) in memory.
// Usage: node del.mjs <rows in test_file_closure_paths>; 2026-12-02, triage of row closure-paths-delete-scan.
import { DatabaseSync } from "node:sqlite";
const db = new DatabaseSync(":memory:");
db.exec(`CREATE TABLE worktrees (id TEXT PRIMARY KEY);
CREATE TABLE test_file_keys (worktree_id TEXT NOT NULL, project TEXT NOT NULL, path TEXT NOT NULL, key TEXT NOT NULL, PRIMARY KEY (worktree_id, project, path)) WITHOUT ROWID;
CREATE INDEX test_file_keys_by_key ON test_file_keys (key);
CREATE TABLE t (worktree_id TEXT NOT NULL, project TEXT NOT NULL, path TEXT NOT NULL, key TEXT NOT NULL, paths BLOB NOT NULL, recorded_at INTEGER NOT NULL, PRIMARY KEY (worktree_id, project, path, key)) STRICT, WITHOUT ROWID;`);
const W = 7, P = 2600;
for (let w = 0; w < W; w++) db.prepare("INSERT INTO worktrees VALUES (?)").run("w" + w);
const ins = db.prepare("INSERT INTO t VALUES (?,?,?,?,?,?)"), insk = db.prepare("INSERT INTO test_file_keys VALUES (?,?,?,?)");
const rows = +process.argv[2];
db.exec("BEGIN");
for (let w = 0; w < W; w++) for (let i = 0; i < P; i++) { insk.run("w"+w,"p","f"+i,"k"+i); if (w*P+i < rows) ins.run("w"+w,"p","f"+i,"k"+i,Buffer.alloc(200),1); }
db.exec("COMMIT");
const del = db.prepare(`DELETE FROM t WHERE (project = ? AND path = ? AND (key = ? OR NOT EXISTS (SELECT 1 FROM test_file_keys k WHERE k.worktree_id = t.worktree_id AND k.project = t.project AND k.path = t.path AND k.key = t.key))) OR worktree_id NOT IN (SELECT id FROM worktrees)`);
const t0 = process.hrtime.bigint();
for (let i = 0; i < 200; i++) del.run("p", "f" + (i * 13 % P), "knew");
console.log(rows, "rows: 200 deletes", Number(process.hrtime.bigint() - t0) / 1e6, "ms");
