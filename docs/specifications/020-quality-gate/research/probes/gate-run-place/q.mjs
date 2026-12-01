// Throwaway probe (row gate-run-place): runs one read-only SQL query on a Squeal store.
// Usage: node q.mjs <store.sqlite|code.sqlite> <file.sql | -e "SQL"> 
// Opens with readOnly: true; never writes or checkpoints.
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
const [path, a, b] = process.argv.slice(2);
const sql = a === "-e" ? b : readFileSync(a, "utf8");
const db = new DatabaseSync(path, { readOnly: true });
const t0 = Date.now();
const rows = db.prepare(sql).all();
console.log(JSON.stringify(rows, null, 0).replace(/\},\{/g, "},\n{"));
console.error(`${rows.length} rows in ${Date.now() - t0} ms`);
db.close();
