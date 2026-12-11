// Throwaway probe: dumps schema, pragmas and meta rows of a Squeal store, read-only.
// Usage: node dump-schema.mjs <path-to-sqlite> [...]
import { DatabaseSync } from "node:sqlite";
for (const path of process.argv.slice(2)) { try { dump(path); } catch (e) { console.log(`== ${path.replace(process.env.HOME, "~")}: ${e.errstr ?? e.message} (errcode ${e.errcode})`); } }
function dump(path) {
  const db = new DatabaseSync(path, { readOnly: true });
  db.exec("PRAGMA busy_timeout = 5000");
  const p = (q) => Object.values(db.prepare(q).get() ?? {})[0];
  console.log(`== ${path.replace(process.env.HOME, "~")}`);
  console.log(`user_version=${p("PRAGMA user_version")} journal_mode=${p("PRAGMA journal_mode")} page_size=${p("PRAGMA page_size")} auto_vacuum=${p("PRAGMA auto_vacuum")} encoding=${p("PRAGMA encoding")} application_id=${p("PRAGMA application_id")}`);
  for (const r of db.prepare("SELECT type, name, sql FROM sqlite_schema ORDER BY type DESC, name").all()) {
    console.log(`${r.type} ${r.name}: ${(r.sql ?? "(auto)").replace(/\s+/g, " ")}`);
  }
  const hasMeta = db.prepare("SELECT 1 FROM sqlite_schema WHERE name='meta'").get();
  if (hasMeta) for (const r of db.prepare("SELECT key, substr(value,1,120) AS v, length(value) AS n FROM meta ORDER BY key").all()) console.log(`meta ${r.key} = ${r.v}${r.n > 120 ? ` ...(${r.n})` : ""}`);
  db.close();
}
