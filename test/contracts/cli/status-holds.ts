import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { codeStorePath } from "../../../src/core/code/store/open.js";
import { resolveCommonDir } from "../../../src/core/fs/git-layout.js";
import { lintStorePath } from "../../../src/core/lint/store/open.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Timing: a lock held across each side's run (review wave 2d B2, round 2
 * N1). An optional store locked while a side runs is read once under the
 * 1,000 ms busy timeout, and the side leaves its section out. The lock goes
 * by a timer `HOLD_MS` after this process acknowledges it, so a reader that
 * kept retrying (the old 5 s budget) reads the store once it is free and
 * ends after the release. Each side must leave the section out, and end
 * before the timer's release: a side that ends after it may have read the
 * store unlocked, which fails as fixture-inconclusive with the timings,
 * never as a silent pass. `HOLD_MS` is 3 s past the busy timeout, room for
 * a slow start on a loaded host and for the TypeScript wrapper's own
 * process start, and short of the 5 s retry, so the old retry ends after
 * the release.
 */

/** How long the lock stays after this process acknowledges it. */
const HOLD_MS = 4_000;

/** How long taking or dropping the lock may take before the case fails. */
const SETTLE_MS = 20_000;

/**
 * The holder: a process of its own, since the binary's run blocks this
 * one's event loop. It takes the lock as a writer would hold it and marks
 * `ready`; once `ack` exists it starts its timer, and it drops the lock when
 * the timer fires or on SIGTERM, then writes how and when to `released`.
 */
const HOLDER = `
const { DatabaseSync } = require("node:sqlite");
const { existsSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");
const [path, dir, holdMs] = process.argv.slice(1);
const db = new DatabaseSync(path);
db.exec("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE");
writeFileSync(join(dir, "ready"), "");
const release = (how) => {
  db.exec("ROLLBACK");
  db.close();
  writeFileSync(join(dir, "released"), JSON.stringify({ how, at: Date.now() }));
  process.exit(0);
};
process.on("SIGTERM", () => release("signal"));
const ack = setInterval(() => {
  if (!existsSync(join(dir, "ack"))) return;
  clearInterval(ack);
  setTimeout(() => release("timer"), Number(holdMs));
}, 2);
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

/** A store locked for one side's run. */
export interface Hold {
  /**
   * Drops the lock if its timer has not, once the side ended at
   * `finishedAt`; throws `fixture-inconclusive` when the timer dropped it
   * before then.
   */
  release(side: string, finishedAt: number): void;
  /** Throws unless the side's status JSON leaves the locked store's section out. */
  omitted(side: string, stdout: Buffer): void;
}

/** The exclusive lock of `store`'s SQLite file at `path`, taken and acknowledged before this returns. */
function holdStoreLock(store: "lint" | "code", path: string): Hold {
  const dir = mkdtempSync(join(tmpdir(), "squeal-hold-"));
  const child = spawn(process.execPath, ["-e", HOLDER, path, dir, String(HOLD_MS)], {
    stdio: "ignore",
  });
  waitFor(join(dir, "ready"), `locking ${path}`);
  writeFileSync(join(dir, "ack"), "");
  const acked = Date.now();
  return {
    release(side, finishedAt) {
      const released = join(dir, "released");
      if (!existsSync(released)) child.kill("SIGTERM");
      waitFor(released, `releasing ${path}`);
      const { how, at } = JSON.parse(readFileSync(released, "utf8")) as {
        how: string;
        at: number;
      };
      rmSync(dir, { recursive: true, force: true });
      if (how === "timer" && at < finishedAt) {
        throw new Error(
          `fixture-inconclusive: ${side}: ${store}.sqlite's lock was taken at 0 ms and its timer ` +
            `released it at ${at - acked} ms, before the run ended at ${finishedAt - acked} ms, ` +
            "so its reader may have read the store unlocked. A loaded host can cause this; so " +
            "does a reader that waits past its 1,000 ms busy timeout, as the old 5 s retry did.",
        );
      }
    },
    omitted(side, stdout) {
      const output = JSON.parse(stdout.toString("utf8")) as Record<string, unknown>;
      if (store in output) {
        throw new Error(`${side} printed \`${store}\` while ${store}.sqlite was locked`);
      }
    },
  };
}

/** The `hold` of a case whose `lint.sqlite` or `code.sqlite` is locked while each side runs. */
export function holdOptionalStore(store: "lint" | "code"): (cwd: string) => Hold {
  return (cwd) => {
    const commonDir = resolveCommonDir(cwd as AbsolutePath);
    if (commonDir === null) throw new Error(`${cwd} has no git dir`);
    return holdStoreLock(
      store,
      store === "lint" ? lintStorePath(commonDir) : codeStorePath(commonDir),
    );
  };
}
