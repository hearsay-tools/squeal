// Throwaway probe: a read-only connection on a live store while TS daemons write. Never writes.
// Usage: node ro-concurrency.mjs <store.sqlite> [iterations] [gapMs]
import { statSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const [path, n = "100", gap = "200"] = process.argv.slice(2);
const db = new DatabaseSync(path, { readOnly: true });
db.exec("PRAGMA busy_timeout = 1000");
const one = (q, ...a) => Object.values(db.prepare(q).get(...a) ?? {})[0];
const wt = one("SELECT worktree_id FROM known_states LIMIT 1");
const times = []; let errors = 0, busy = 0, versions = new Set(), writeTry = null;
for (let i = 0; i < Number(n); i++) {
  const t = performance.now();
  try {
    db.exec("BEGIN");
    one("SELECT count(*) FROM known_states WHERE worktree_id = ?", wt);
    one("SELECT value FROM meta WHERE key = ?", `states-marker.${wt}`);
    db.exec("COMMIT");
    versions.add(one("PRAGMA data_version"));
  } catch (e) { errors++; if (e.errcode === 5 || e.errcode === 6) busy++; try { db.exec("ROLLBACK"); } catch {} }
  times.push(performance.now() - t);
  await new Promise((r) => setTimeout(r, Number(gap)));
}
try { db.exec("UPDATE meta SET value = value WHERE 0"); writeTry = "no error"; } catch (e) { writeTry = `${e.errstr} (${e.errcode})`; }
times.sort((a, b) => a - b);
const q = (p) => times[Math.floor((times.length - 1) * p)].toFixed(2);
console.log(`reads=${times.length} errors=${errors} busy=${busy} p50=${q(0.5)}ms p95=${q(0.95)}ms max=${q(1)}ms`);
console.log(`distinct data_version values seen=${versions.size} (more than 1 = another connection committed meanwhile)`);
console.log(`journal_mode=${one("PRAGMA journal_mode")} wal bytes now=${statSync(path + "-wal").size} write attempt: ${writeTry}`);
db.close();
