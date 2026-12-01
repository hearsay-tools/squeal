// Throwaway: prints, read-only, how many runs of the store are in flight since <ms> (started in the
// last 10 minutes before it and not ended), or with "started", how many started at or after <ms>.
import { DatabaseSync } from "node:sqlite";
const [store, since, mode] = process.argv.slice(2);
try {
  const db = new DatabaseSync(store, { readOnly: true, timeout: 1000 });
  const sql = mode === "started"
    ? "select count(*) n from runs where started_at >= ?"
    : "select count(*) n from runs where ended_at is null and started_at >= ? - 600000";
  console.log(db.prepare(sql).get(Number(since)).n);
} catch { console.log(0); }
