// Throwaway probe (row 025-47): the full-states read `readHeader` makes when
// no states are given (`store.knownStates.list(worktreeId)`), timed per
// worktree of a store copy, with its query plan. Read-only.
// Usage: node states-query-scaling.mjs <store copy>
import { DatabaseSync } from "node:sqlite";

const db = new DatabaseSync(process.argv[2], { readOnly: true });
const SQL = `SELECT s.*, c.project AS check_project, c.test_path AS check_test_path, c.kind AS check_kind,
  c.full_name AS check_full_name FROM known_states s JOIN checks c ON c.id = s.check_id
  WHERE s.worktree_id = ? ORDER BY c.project, c.test_path, c.kind, c.full_name`;
console.log("plan:", db.prepare(`EXPLAIN QUERY PLAN ${SQL}`).all("x").map((r) => r.detail).join(" | "));
const unordered = SQL.replace(/ORDER BY .*/s, "");
const counts = db
  .prepare("SELECT worktree_id AS id, count(*) AS n FROM known_states GROUP BY worktree_id ORDER BY n")
  .all();
const time = (sql, id) => {
  const st = db.prepare(sql);
  let best = Infinity;
  for (let i = 0; i < 3; i++) {
    const t0 = performance.now();
    st.all(id);
    best = Math.min(best, performance.now() - t0);
  }
  return best;
};
console.log("states  ordered_ms  unordered_ms");
for (const { id, n } of counts.filter((_, i, a) => i % Math.ceil(a.length / 8) === 0 || i === a.length - 1)) {
  console.log(`${String(n).padStart(6)}  ${time(SQL, id).toFixed(1).padStart(10)}  ${time(unordered, id).toFixed(1).padStart(12)}`);
}
