import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { codeStorePath } from "../../../src/core/code/store/open.js";
import { resolveCommonDir } from "../../../src/core/fs/git-layout.js";
import { lintStorePath } from "../../../src/core/lint/store/open.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Timing: a lock held across each side's run (review wave 2d B2). An
 * optional store, locked when the run starts and free again `HOLD_MS`
 * after, is read once under the 1,000 ms busy timeout by both sides, which
 * leave its section out; a reader that retried for its 5 s budget would
 * read it once the lock goes. `HOLD_MS` sits 2 s past the busy timeout and
 * 2 s short of the retry budget, so a run that is slow to reach the store
 * on a loaded host still meets the lock.
 */

/** How long the lock stays after it is taken. */
const HOLD_MS = 3_000;

/** How long taking or dropping the lock may take before the case fails. */
const SETTLE_MS = 20_000;

/**
 * The holder: a process of its own, since the binary's run blocks this
 * one's event loop. It takes the lock as a writer would hold it, marks
 * `ready`, and drops it after `holdMs` or on SIGTERM, then marks `released`.
 */
const HOLDER = `
const { DatabaseSync } = require("node:sqlite");
const { writeFileSync } = require("node:fs");
const [path, ready, released, holdMs] = process.argv.slice(1);
const db = new DatabaseSync(path);
db.exec("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE");
writeFileSync(ready, "");
const release = () => {
  db.exec("ROLLBACK");
  db.close();
  writeFileSync(released, "");
  process.exit(0);
};
setTimeout(release, Number(holdMs));
process.on("SIGTERM", release);
`;

/** Blocks until `path` exists; throws after `SETTLE_MS`. */
function waitFor(path: string, what: string): void {
  const tick = new Int32Array(new SharedArrayBuffer(4));
  const until = Date.now() + SETTLE_MS;
  while (!existsSync(path)) {
    if (Date.now() > until) throw new Error(`${what} took over ${SETTLE_MS} ms`);
    Atomics.wait(tick, 0, 0, 10);
  }
}

/**
 * The exclusive lock of the SQLite file at `path`, taken before this
 * returns and dropped `HOLD_MS` later; the returned function drops it at
 * once if it is still held, and returns once it is.
 */
export function holdStoreLock(path: string): () => void {
  const dir = mkdtempSync(join(tmpdir(), "squeal-hold-"));
  const ready = join(dir, "ready");
  const released = join(dir, "released");
  const child = spawn(process.execPath, ["-e", HOLDER, path, ready, released, String(HOLD_MS)], {
    stdio: "ignore",
  });
  waitFor(ready, `locking ${path}`);
  return () => {
    if (!existsSync(released)) child.kill("SIGTERM");
    waitFor(released, `releasing ${path}`);
    rmSync(dir, { recursive: true, force: true });
  };
}

/** The `hold` of a case whose `lint.sqlite` or `code.sqlite` is locked while it runs. */
export function holdOptionalStore(store: "lint" | "code"): (cwd: string) => () => void {
  return (cwd) => {
    const commonDir = resolveCommonDir(cwd as AbsolutePath);
    if (commonDir === null) throw new Error(`${cwd} has no git dir`);
    return holdStoreLock(store === "lint" ? lintStorePath(commonDir) : codeStorePath(commonDir));
  };
}
