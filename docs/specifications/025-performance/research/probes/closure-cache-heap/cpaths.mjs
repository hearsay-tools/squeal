// Throwaway (sandbox only): read-only, the store's test_file_closure_paths table (row 025-42's
// repair): whether it exists, its rows, and the bytes of its values (sum of length() of every
// column; dbstat's page bytes too when the build of SQLite has it). Usage: node cpaths.mjs <store>
import { DatabaseSync } from "node:sqlite";
const db = new DatabaseSync(process.argv[2], { readOnly: true });
const T = "test_file_closure_paths";
const out = { exists: db.prepare("select count(*) n from sqlite_master where type='table' and name=?").get(T).n === 1 };
if (out.exists) {
  const cols = db.prepare(`pragma table_info(${T})`).all().map((r) => r.name);
  out.cols = cols;
  out.rows = db.prepare(`select count(*) n from ${T}`).get().n;
  out.valueBytes = db.prepare(`select coalesce(sum(${cols.map((c) => `coalesce(length("${c}"),0)`).join("+")}),0) b from ${T}`).get().b;
  try { out.pageBytes = db.prepare("select sum(pgsize) b from dbstat where name like ?").get(`%${T}%`).b; } catch (e) { out.pageBytes = `no dbstat: ${e.message}`; }
}
console.log(JSON.stringify(out));
