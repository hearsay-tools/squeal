// Throwaway probe (row gate-run-place): of the current keys live daemons hold,
// how many have results (store.sqlite) and how many a coverage record
// (code.sqlite), the two things the gate's stores lookup needs (stored.ts
// evidenceAt). Read-only connections. Usage: node keys-covered.mjs <squeal-dir>
import { DatabaseSync } from "node:sqlite";
const dir = process.argv[2];
const main = new DatabaseSync(`${dir}/store.sqlite`, { readOnly: true });
const code = new DatabaseSync(`${dir}/code.sqlite`, { readOnly: true });
const keys = main.prepare(`
  select t.key from test_file_keys t join worktrees w on w.id = t.worktree_id
  where w.daemon_heartbeat_at > (strftime('%s','now') - 600) * 1000
    and t.key is not null and t.pending is null limit 300`).all().map((r) => r.key);
const result = main.prepare("select 1 from results where key = ? limit 1");
const cover = code.prepare("select 1 from coverage where result_key = ? limit 1");
let withResults = 0, withCoverage = 0, both = 0;
for (const k of keys) {
  const r = result.get(k) !== undefined, c = cover.get(k) !== undefined;
  withResults += r; withCoverage += c; both += r && c;
}
console.log(JSON.stringify({ keys: keys.length, withResults, withCoverage, both }));
