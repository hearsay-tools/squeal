// Row 011-487 R1, throwaway. Reads the Squawk store read-only (node:sqlite
// readOnly): for one worktree, every test file whose shared closure row
// another worktree wrote, whether a result is stored at the key this
// worktree holds, and where those results came from. Writes nothing.
// Usage: STORE=<path to store.sqlite> [WT=<worktree row id>] node squawk-keys.mjs
import { DatabaseSync } from "node:sqlite";

const db = new DatabaseSync(process.env.STORE, { readOnly: true });
const worktrees = process.env.WT
  ? [process.env.WT]
  : db.prepare("SELECT DISTINCT worktree_id AS id FROM test_file_keys").all().map((r) => r.id);
const out = [];
for (const wt of worktrees) out.push(one(wt));
const total = { worktrees: out.length, keyed: 0, borrowed: 0, borrowedWithResults: 0, writerHoldsSameKey: 0, sources: {} };
for (const o of out) {
  total.keyed += o.summary.keyed;
  total.borrowed += o.summary.borrowed;
  for (const p of Object.values(o.summary.borrowedByProject)) {
    total.borrowedWithResults += p.withResults;
    total.writerHoldsSameKey += p.writerHoldsSameKey;
    for (const [k, v] of Object.entries(p.sources)) total.sources[k] = (total.sources[k] ?? 0) + v;
  }
}
console.log(JSON.stringify({ at: new Date().toISOString(), total, worktrees: out }, null, 1));
db.close();

function one(wt) {
const rows = db
  .prepare(
    `SELECT k.project, k.path, k.key, f.updated_by AS writer, f.updated_at
       FROM test_file_keys k LEFT JOIN test_files f ON f.project = k.project AND f.path = k.path
      WHERE k.worktree_id = ?`,
  )
  .all(wt);
const byResult = db.prepare(
  `SELECT r.worktree_id AS wt, r.run_id AS run, r.commit_sha AS sha, r.outcome, r.recorded_at
     FROM results r WHERE r.key = ? ORDER BY r.recorded_at`,
);
const keyHolders = db.prepare(
  "SELECT worktree_id FROM test_file_keys WHERE project = ? AND path = ? AND key = ? AND worktree_id != ?",
);
const summary = { worktree: wt, files: rows.length, keyed: 0, ownList: 0, borrowed: 0, borrowedByProject: {} };
const borrowedHits = [];
for (const row of rows) {
  if (row.key === null) continue;
  summary.keyed += 1;
  if (row.writer === wt || row.writer === null) {
    summary.ownList += 1;
    continue;
  }
  summary.borrowed += 1;
  const p = (summary.borrowedByProject[row.project] ??= { borrowed: 0, withResults: 0, writerHoldsSameKey: 0, sources: {} });
  p.borrowed += 1;
  if (keyHolders.all(row.project, row.path, row.key, wt).some((h) => h.worktree_id === row.writer))
    p.writerHoldsSameKey += 1;
  const results = byResult.all(row.key);
  if (results.length === 0) continue;
  p.withResults += 1;
  const first = results[0];
  const source = first.run.startsWith("import") ? "import" : first.wt === wt ? "own run" : first.wt === row.writer ? "list writer's run" : "third worktree's run";
  p.sources[source] = (p.sources[source] ?? 0) + 1;
  if (borrowedHits.length < 3) borrowedHits.push({ path: row.path, project: row.project, source, results: results.length, runs: [...new Set(results.map((r) => r.run))].slice(0, 3), sha: first.sha?.slice(0, 10) ?? null });
}
return { summary, borrowedHits };
}
