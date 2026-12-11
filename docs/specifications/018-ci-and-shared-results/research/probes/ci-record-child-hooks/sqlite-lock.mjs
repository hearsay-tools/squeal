// Throwaway probe (row ci-record-child-hooks): does an open+close of a SQLite
// database file by other code in the same process drop that process's locks?
// Usage: node sqlite-lock.mjs <dir> <touch: 0|1>
import { DatabaseSync } from "node:sqlite";
import { openSync, closeSync, existsSync, rmSync, mkdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
const [dir, touch, mode] = process.argv.slice(2);
if (mode === "other") {
  // Process B: try to take the write lock with no wait.
  const db = new DatabaseSync(join(dir, "db.sqlite"));
  db.exec("PRAGMA busy_timeout = 0");
  try { db.exec("BEGIN IMMEDIATE"); console.log("B: write lock TAKEN"); db.exec("ROLLBACK"); }
  catch (e) { console.log("B: write lock refused:", e.message); }
  db.close();
  console.log("B: wal exists after B closed:", existsSync(join(dir, "db.sqlite-wal")));
  process.exit(0);
}
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const file = join(dir, "db.sqlite");
const a = new DatabaseSync(file);
a.exec("PRAGMA journal_mode = " + (process.env.JM ?? "DELETE"));
a.exec("CREATE TABLE t (x)");
a.exec("BEGIN IMMEDIATE");
a.exec("INSERT INTO t VALUES (1)");
if (touch === "1") closeSync(openSync(file, "r")); // what the CI evidence hook does to hash a read
const b = spawnSync(process.execPath, [process.argv[1], dir, touch, "other"], { encoding: "utf8" });
process.stdout.write(b.stdout + b.stderr);
try { a.exec("COMMIT"); console.log("A: commit ok"); } catch (e) { console.log("A: commit failed:", e.message); }
try { console.log("A: rows", a.prepare("SELECT count(*) c FROM t").get().c); } catch (e) { console.log("A: read failed:", e.message); }
