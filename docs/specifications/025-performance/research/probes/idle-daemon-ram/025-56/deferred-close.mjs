// Probe (row 025-56): does a closed connection's file descriptor stay open while another
// connection of the process holds the file? Run in an empty temporary directory: `node deferred-close.mjs`.
import { DatabaseSync } from "node:sqlite";
import { readdirSync, readlinkSync } from "node:fs";
const count = () => readdirSync("/proc/self/fd").map((f) => { try { return readlinkSync(`/proc/self/fd/${f}`); } catch { return ""; } }).filter((t) => t.endsWith("/t.sqlite")).length;
const a = new DatabaseSync("t.sqlite");
a.exec("PRAGMA journal_mode = WAL; CREATE TABLE IF NOT EXISTS x(v)");
console.log("one held:", count());
const b = new DatabaseSync("t.sqlite"); b.prepare("SELECT * FROM x").all(); b.close();
console.log("after another opened+closed, a idle:", count());
a.exec("BEGIN"); a.prepare("SELECT * FROM x").all();
const c = new DatabaseSync("t.sqlite"); c.prepare("SELECT * FROM x").all(); c.close();
console.log("after another opened+closed while a in read txn:", count());
a.exec("COMMIT");
console.log("after a commits:", count());
