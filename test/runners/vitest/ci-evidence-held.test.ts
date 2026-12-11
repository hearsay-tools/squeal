import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readRecorded } from "../../../src/core/ci/inputs.js";
import { atEnd, blob, fill, run, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107 (a), spec 018 D9: the evidence never opens and closes a file
 * its own process holds open. Closing any descriptor drops the process's
 * POSIX locks on that file, SQLite's included, so a recorded process that
 * holds a write lock and then reads its own database file (`existsSync`, as
 * `openStore` does) would hand the lock to another process. Since review
 * 0.1.803 B3 (option (ii)) the hook opens no file it reads: a read is the
 * file's signature, certified after the command. The database file changes
 * after its read (the commit writes it), so it is never certified.
 */

/** Process A: a write transaction, then reads of its own database file; then process B tries the lock. */
const HOLDER = `import { DatabaseSync } from "node:sqlite";
import { cpSync, existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
const [mode, read] = process.argv.slice(2);
const a = new DatabaseSync("db.sqlite");
a.exec("PRAGMA journal_mode = " + mode);
a.exec("CREATE TABLE t (x)");
a.exec("BEGIN IMMEDIATE");
a.exec("INSERT INTO t VALUES (1)");
const reads = {
  stat: () => { existsSync("db.sqlite"); statSync("db.sqlite"); },
  resolve: () => createRequire(import.meta.url).resolve("./db.sqlite"),
  realpath: () => realpathSync("db.sqlite", { [Symbol("metadata")]: true }),
  copy: () => cpSync("db.sqlite", "copy.sqlite", { filter: () => false }),
  rejected: () => { try { readFileSync("db.sqlite", { flag: "wx" }); } catch {} },
};
reads[read]();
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
const holder = (mode: string, recorded: boolean, read = "stat") => {
  const root = join(temp(), "root");
  fill(root, { "holder.mjs": HOLDER, "other.mjs": OTHER, "kept.txt": "kept" });
  const evidence = temp();
  const out = run(root, recorded ? { evidence } : {}, ["holder.mjs", mode, read], {
    NODE_NO_WARNINGS: "1",
  });
  const { evidence: kept, touched } = readRecorded(evidence, atEnd(root));
  return { out: JSON.parse(out.trim()) as unknown, evidence: kept, touched };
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
    expect(recorded.touched).toContain("db.sqlite");
    expect(recorded.evidence["kept.txt"]).toBe(blob("kept"));
    expect(recorded.evidence["holder.mjs"]).toBe(blob(HOLDER));
  });

  // Review 0.1.803 B2: none of these calls opens the file, so a lock goes only by the hook's read.
  const READS = ["resolve", "realpath", "copy", "rejected"];
  const MODES = [
    ["DELETE", { b: "refused", rows: 1 }],
    ["WAL", { b: "refused wal", rows: 1 }],
  ] as const;
  it.each(READS.flatMap((read) => MODES.map(([mode, out]) => [read, mode, out] as const)))(
    "keeps it through a %s read of its database file in %s mode, as unrecorded",
    (read, mode, expected) => {
      expect(holder(mode, false, read).out).toEqual(expected);
      const recorded = holder(mode, true, read);
      expect(recorded.out).toEqual(expected);
      expect(Object.keys(recorded.evidence)).not.toContain("db.sqlite");
      expect(recorded.touched).toContain("db.sqlite");
    },
  );
});
