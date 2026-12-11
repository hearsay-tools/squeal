// Probe (row 025-56): private memory before and after `PRAGMA shrink_memory` on connections
// whose page caches a scan warmed. Run on a temporary store: `node shrink.mjs <empty dir>`.
// Prints RssAnon + RssShmem (as `readMemory` in src/core/daemon/idle-gc.ts) at each step.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const dir = process.argv[2];
if (dir === undefined) throw new Error("usage: node shrink.mjs <empty dir>");
const path = join(dir, "probe.sqlite");
const CONNECTIONS = Number(process.argv[3] ?? 3);
const MIB = 2 ** 20;
const priv = () => {
  const status = readFileSync("/proc/self/status", "utf8");
  const kib = (f) => Number(new RegExp(`^${f}:\\s+(\\d+)`, "m").exec(status)?.[1]);
  return ((kib("RssAnon") + kib("RssShmem")) * 1024) / MIB;
};
const line = (what) => console.log(`${what.padEnd(48)} ${priv().toFixed(1)} MiB private`);

const seed = new DatabaseSync(path);
seed.exec("PRAGMA journal_mode = WAL; CREATE TABLE t(id INTEGER PRIMARY KEY, v BLOB)");
seed.exec("BEGIN");
const insert = seed.prepare("INSERT INTO t(v) VALUES (randomblob(1000))");
for (let i = 0; i < 60_000; i++) insert.run(); // about 64 MB of pages
seed.exec("COMMIT");
seed.exec("PRAGMA wal_checkpoint(TRUNCATE)");
seed.close();
line("seeded, no connection open");

const held = [];
for (let i = 0; i < CONNECTIONS; i++) {
  const db = new DatabaseSync(path);
  db.exec("PRAGMA cache_size = -16384; PRAGMA temp_store = MEMORY");
  held.push(db);
}
line(`${CONNECTIONS} connections open`);
for (const db of held) db.prepare("SELECT sum(length(v)) FROM t").get();
line(`each scanned the table (16 MiB cache each)`);
for (const db of held) db.exec("PRAGMA shrink_memory");
line("PRAGMA shrink_memory on each");
for (const db of held) db.prepare("SELECT count(*) FROM t WHERE id < 100").get();
line("a small read on each after it");
for (const db of held) db.close();
line("all closed");
