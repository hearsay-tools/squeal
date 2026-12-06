// Throwaway: run one read-only SQL query against a Squeal store. Usage: node q.mjs <store> "<sql>"
import { DatabaseSync } from "node:sqlite";
const [store, sql] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true });
const rows = db.prepare(sql).all();
for (const r of rows) console.log(JSON.stringify(r));
