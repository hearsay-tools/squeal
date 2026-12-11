// Probe (row 025-56): with a 2 MiB page cache, does a 15 MB write transaction write WAL frames
// before its commit, with cache_spill on and off? Run in an empty temporary directory: `node spill.mjs`.
import { DatabaseSync } from "node:sqlite";
import { statSync, rmSync } from "node:fs";
for (const spill of ["ON", "OFF"]) {
  for (const f of ["s.sqlite", "s.sqlite-wal", "s.sqlite-shm"]) rmSync(f, { force: true });
  const db = new DatabaseSync("s.sqlite");
  db.exec("PRAGMA journal_mode = WAL; PRAGMA cache_size = -2048; CREATE TABLE t(v BLOB)");
  db.exec(`PRAGMA cache_spill = ${spill}`);
  db.exec("BEGIN IMMEDIATE");
  const ins = db.prepare("INSERT INTO t VALUES (randomblob(3000))");
  for (let i = 0; i < 5000; i++) ins.run(); // ~15 MB of dirty pages
  const mid = statSync("s.sqlite-wal").size;
  db.exec("COMMIT");
  console.log(`cache_spill=${spill}: WAL bytes before commit ${mid}, after ${statSync("s.sqlite-wal").size}`);
  db.close();
}
