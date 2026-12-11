import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readRecorded } from "../../../src/core/ci/inputs.js";
import { atEnd, fill, run, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107, review 0.1.803 B3 (spec 018 D9): POSIX locks belong to the
 * process, so another thread's lock on a file would go when the hook closed
 * its own descriptor of it; no check before an open can see a thread that
 * opens and locks the file in between. Since the human's option (ii)
 * (2026-12-11) the hook opens no file it reads: it takes the file's
 * signature, certified after the command. A Worker that locks the store
 * during the hook's read keeps its lock (item 3), as one that holds it
 * already (3b) and a store opened on a freed descriptor (4) do; the store,
 * written after the read, is never certified.
 *
 * The moment is made with barriers, not timing: a preload loaded before the
 * hooks wraps `fs.lstatSync`, which the hooks take as their own, and at the
 * hook's `lstat` of `db.sqlite` wakes the Worker and waits until it holds a
 * write transaction. Unrecorded, nothing calls that wrapper (`existsSync`
 * does not), so the script makes the same handshake itself after its read,
 * and both runs hold the same lock; `during` says which one did.
 */

const SHIM = `const fs = require("node:fs");
const { isMainThread } = require("node:worker_threads");
const { lstatSync } = fs;
if (isMainThread) {
  fs.lstatSync = function (path, ...rest) {
    const barrier = globalThis.__barrier;
    if (barrier && String(path).endsWith("db.sqlite")) {
      globalThis.__barrier = undefined;
      barrier();
    }
    return lstatSync.call(this, path, ...rest);
  };
}
`;

/** Holds a write transaction once told, until told again; or, with `cycle`, opens, locks and closes a store in turn. */
const WORKER = `const { DatabaseSync } = require("node:sqlite");
const { workerData: flag } = require("node:worker_threads");
Atomics.wait(flag, 0, 0, 30_000);
const db = new DatabaseSync("db.sqlite");
db.exec("BEGIN IMMEDIATE");
db.exec("INSERT INTO t VALUES (2)");
Atomics.store(flag, 0, 2);
Atomics.notify(flag, 0);
Atomics.wait(flag, 0, 2, 30_000);
db.exec("COMMIT");
db.close();
`;

const SCRIPT = `import { DatabaseSync } from "node:sqlite";
import { existsSync, statSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { Worker } from "node:worker_threads";
const [mode, order] = process.argv.slice(2);
const setup = new DatabaseSync("db.sqlite");
setup.exec("PRAGMA journal_mode = " + mode);
setup.exec("CREATE TABLE t (x)");
setup.close();
const flag = new Int32Array(new SharedArrayBuffer(4));
const worker = new Worker(new URL("./worker.cjs", import.meta.url), { workerData: flag });
const hold = () => {
  Atomics.store(flag, 0, 1);
  Atomics.notify(flag, 0);
  Atomics.wait(flag, 0, 1, 30_000);
};
const other = () => spawnSync(process.execPath, ["other.mjs"], { encoding: "utf8" }).stdout.trim();
let b;
let during;
if (order === "between") {
  // The Worker locks during the hook's read.
  globalThis.__barrier = hold;
  existsSync("db.sqlite");
  during = globalThis.__barrier === undefined;
  if (Atomics.load(flag, 0) === 0) hold();
  b = other();
} else if (order === "held") {
  // The Worker holds the store while this thread reads it.
  hold();
  existsSync("db.sqlite");
  statSync("db.sqlite");
  b = other();
} else {
  // This thread closes its store and opens another on the descriptor it freed, locks it, then reads it.
  const first = new DatabaseSync("first.sqlite");
  first.exec("CREATE TABLE t (x)");
  existsSync("first.sqlite");
  first.close();
  const db = new DatabaseSync("db.sqlite");
  db.exec("BEGIN IMMEDIATE");
  db.exec("INSERT INTO t VALUES (1)");
  existsSync("db.sqlite");
  b = other();
  db.exec("COMMIT");
  db.close();
  hold();
}
Atomics.store(flag, 0, 3);
Atomics.notify(flag, 0);
await new Promise((resolve) => worker.on("exit", resolve));
console.log(JSON.stringify({ b, during }));
`;

/** An independent process: takes the write lock without waiting, if it can. */
const OTHER = `import { DatabaseSync } from "node:sqlite";
const b = new DatabaseSync("db.sqlite");
b.exec("PRAGMA busy_timeout = 0");
let lock;
try { b.exec("BEGIN IMMEDIATE"); lock = "taken"; b.exec("ROLLBACK"); } catch { lock = "refused"; }
b.close();
console.log(lock);
`;

/** The script in a new root, recorded or not, with `order`: what it printed, and what it recorded. */
function threads(mode: string, order: string, recorded: boolean) {
  const root = join(temp(), "root");
  fill(root, { "shim.cjs": SHIM, "worker.cjs": WORKER, "script.mjs": SCRIPT, "other.mjs": OTHER });
  const evidence = temp();
  const args = ["--require", "./shim.cjs", "script.mjs", mode, order];
  const out = run(root, recorded ? { evidence } : {}, args, { NODE_NO_WARNINGS: "1" });
  return { out: JSON.parse(out.trim()) as unknown, recorded: readRecorded(evidence, atEnd(root)) };
}

const MODES = ["DELETE", "WAL"];

describe("a recorded process keeps another thread's locks (review 0.1.803 B3)", () => {
  it.each(MODES)("when a Worker locks the store during the hook's read, %s", (mode) => {
    expect(threads(mode, "between", false).out).toEqual({ b: "refused", during: false });
    const { out, recorded } = threads(mode, "between", true);
    expect(out).toEqual({ b: "refused", during: true });
    expect(Object.keys(recorded.evidence)).not.toContain("db.sqlite");
    expect(recorded.touched).toContain("db.sqlite");
  });

  it.each(MODES)("when a Worker holds the store this thread reads, %s", (mode) => {
    expect(threads(mode, "held", false).out).toEqual({ b: "refused" });
    const { out, recorded } = threads(mode, "held", true);
    expect(out).toEqual({ b: "refused" });
    expect(Object.keys(recorded.evidence)).not.toContain("db.sqlite");
    expect(recorded.touched).toContain("db.sqlite");
  });

  it.each(MODES)(
    "when a store opens on the descriptor another closed, then is read, %s",
    (mode) => {
      expect(threads(mode, "reused", false).out).toEqual({ b: "refused" });
      const { out, recorded } = threads(mode, "reused", true);
      expect(out).toEqual({ b: "refused" });
      expect(Object.keys(recorded.evidence)).not.toContain("db.sqlite");
      expect(recorded.touched).toContain("db.sqlite");
    },
  );
});
