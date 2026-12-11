import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readEvidence } from "../../../src/core/ci/inputs.js";
import { blob, fill, run, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107 (a), spec 018 D9: the evidence never opens and closes a file
 * its own process holds open. Closing any descriptor drops the process's
 * POSIX locks on that file, SQLite's included, so a recorded process that
 * holds a write lock and then reads its own database file (`existsSync`, as
 * `openStore` does) would hand the lock to another process. Such a read
 * takes no hash and cancels the path: the file is never certified.
 */

/** Process A: a write transaction, then reads of its own database file; then process B tries the lock. */
const HOLDER = `import { DatabaseSync } from "node:sqlite";
import { existsSync, readFileSync, statSync } from "node:fs";
import { spawnSync } from "node:child_process";
const mode = process.argv[2];
const a = new DatabaseSync("db.sqlite");
a.exec("PRAGMA journal_mode = " + mode);
a.exec("CREATE TABLE t (x)");
a.exec("BEGIN IMMEDIATE");
a.exec("INSERT INTO t VALUES (1)");
existsSync("db.sqlite");
statSync("db.sqlite");
readFileSync("kept.txt");
const b = spawnSync(process.execPath, ["other.mjs"], { encoding: "utf8" });
a.exec("COMMIT");
const rows = a.prepare("SELECT count(*) AS c FROM t").get().c;
console.log(JSON.stringify({ b: b.stdout.trim(), rows }));
`;

/** Process B: takes the write lock without waiting, if it can. */
const OTHER = `import { DatabaseSync } from "node:sqlite";
import { existsSync } from "node:fs";
const b = new DatabaseSync("db.sqlite");
b.exec("PRAGMA busy_timeout = 0");
let lock;
try { b.exec("BEGIN IMMEDIATE"); lock = "taken"; b.exec("ROLLBACK"); } catch { lock = "refused"; }
b.close();
console.log(lock + (existsSync("db.sqlite-wal") ? " wal" : ""));
`;

/** The holder in a new root, recorded or not: what it printed, and the evidence it took. */
const holder = (mode: string, recorded: boolean) => {
  const root = join(temp(), "root");
  fill(root, { "holder.mjs": HOLDER, "other.mjs": OTHER, "kept.txt": "kept" });
  const evidence = temp();
  const out = run(root, recorded ? { evidence } : {}, ["holder.mjs", mode], {
    NODE_NO_WARNINGS: "1",
  });
  return { out: JSON.parse(out.trim()) as unknown, evidence: readEvidence(evidence) };
};

describe("a recorded process keeps the locks it holds (row 018-107 (a))", () => {
  it.each([
    ["DELETE", { b: "refused", rows: 1 }],
    ["WAL", { b: "refused wal", rows: 1 }],
  ])("keeps its SQLite write lock in %s journal mode, as unrecorded", (mode, expected) => {
    expect(holder(mode, false).out).toEqual(expected);
    const recorded = holder(mode, true);
    expect(recorded.out).toEqual(expected);
    // The database file it held open is never certified; what it read otherwise is.
    expect(Object.keys(recorded.evidence)).not.toContain("db.sqlite");
    expect(recorded.evidence["kept.txt"]).toBe(blob("kept"));
    expect(recorded.evidence["holder.mjs"]).toBe(blob(HOLDER));
  });
});
