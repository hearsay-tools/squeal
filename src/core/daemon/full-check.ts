import { spawn } from "node:child_process";
import { argv0For, storeCheckLabel } from "../process-label.js";
import type { StoreMark } from "../store/mark.js";
import { isCorruption } from "../store/open.js";
import { storePaths } from "../store/paths.js";
import { slicedWrite } from "../store/sliced-write.js";
import type { AbsolutePath, EpochMs } from "../types/common.js";
import type { Store } from "../types/store.js";
import { type Claim, claimFullCheck, keepClaim, releaseClaim } from "./full-check-claim.js";
import { lowerProcess, TEST_NICE } from "./low-priority.js";
import { DAEMON_START_BUSY_TIMEOUT_MS } from "./open.js";
import { DAEMON_MARK_WAIT_MS, markFault, storeFileOrNull } from "./store-fault.js";
import type { StoreFile } from "./store-file.js";

/** The check stops at this many problems: a store that has them is moved aside anyway. */
const MAX_PROBLEMS = 10;

/**
 * The check's process: opens the store read-only and prints what
 * `integrity_check` found, or the error that stopped it, as JSON. Code of its
 * own, so it needs no file beside the bundle.
 */
const SCRIPT = `
const { DatabaseSync } = require("node:sqlite");
let out;
try {
  const db = new DatabaseSync(process.argv[1], { readOnly: true });
  db.exec("PRAGMA busy_timeout = 5000");
  const rows = db.prepare("PRAGMA integrity_check(" + Number(process.argv[2]) + ")").all();
  out = { messages: rows.map((row) => String(row.integrity_check)) };
  db.close();
} catch (error) {
  out = { error: String(error && error.message), errcode: error && error.errcode };
}
process.stdout.write(JSON.stringify(out));
`;

/** What a full check found: nothing, a fault, or no answer (it could not run, or was stopped). */
export type FullCheckOutcome =
  | { readonly ok: true }
  | { readonly problem: string }
  | { readonly unrun: string };

/** A full check in its own process. */
export interface FullCheck {
  readonly pid: number | undefined;
  readonly done: Promise<FullCheckOutcome>;
  stop(): void;
}

/**
 * Runs `integrity_check` on `database` in a child process at nice 10, as
 * test processes run (001 D11 Priority), so the daemon's main thread answers
 * hooks meanwhile and the 24 s on an 850 MB store yield to other work (row
 * 011-223). On Linux `label` is its argv0 (005 D3, row 005-88), display
 * only; without one argv0 stays Node's path.
 */
export function runFullCheck(
  database: AbsolutePath,
  label?: string,
  nice: number = TEST_NICE,
): FullCheck {
  const { NODE_OPTIONS: _, ...env } = process.env;
  const child = spawn(process.execPath, ["-e", SCRIPT, database, String(MAX_PROBLEMS)], {
    argv0: argv0For(label ?? null),
    env,
    stdio: ["ignore", "pipe", "ignore"],
  });
  if (child.pid !== undefined) lowerProcess(child.pid, nice);
  const done = new Promise<FullCheckOutcome>((resolve) => {
    let out = "";
    child.stdout.setEncoding("utf8").on("data", (chunk: string) => {
      out += chunk;
    });
    child.on("error", (error) => resolve({ unrun: error.message }));
    child.on("close", (code, signal) => resolve(outcomeOf(out, code, signal)));
  });
  return { pid: child.pid, done, stop: () => void child.kill() };
}

function outcomeOf(out: string, code: number | null, signal: string | null): FullCheckOutcome {
  try {
    const read = JSON.parse(out) as { messages?: unknown; error?: unknown; errcode?: unknown };
    if (Array.isArray(read.messages)) {
      const messages = read.messages.map(String);
      return messages.length === 1 && messages[0] === "ok"
        ? { ok: true }
        : { problem: messages.join("; ") };
    }
    if (typeof read.error === "string") {
      return isCorruption({ errcode: read.errcode })
        ? { problem: read.error }
        : { unrun: read.error };
    }
  } catch {
    // No answer printed: the process died or was stopped.
  }
  return { unrun: `the check's process ended with ${signal ?? `code ${code}`}` };
}

export interface FullCheckContext {
  readonly store: Store;
  readonly commonDir: AbsolutePath;
  readonly now: () => EpochMs;
  /** A persisted note, for status. */
  readonly note: (text: string) => void;
  readonly log: (line: string) => void;
  /** Row 011-391: shown a failure of the claim's store work first (`storeFaults`). */
  readonly storeFault?: (error: unknown) => boolean;
  /** Default `runFullCheck`; `label` is the check's `storeCheckLabel`. */
  readonly run?: (database: AbsolutePath, label: string, nice?: number) => FullCheck;
  /** Configured `runner.nice` read at daemon start (row 025-46); default `TEST_NICE`. */
  readonly nice?: number;
}

/**
 * How long a claim given back may wait for a busy store (review 0.1.329, B1):
 * the start's own bound, `DAEMON_START_BUSY_TIMEOUT_MS`. Past it the claim
 * stays, logged, and no full check runs on the store that day.
 */
export const RELEASE_WITHIN_MS = DAEMON_START_BUSY_TIMEOUT_MS;

/**
 * Row 011-226, once the daemon serves: takes the day's claim and, holding
 * it, runs the full check off the main thread. A fault marks the store
 * (`markFault`) and leaves a note; every daemon on the store exits at its
 * next heartbeat (`storeCondemned`), and the next start moves the store
 * aside. Row 011-235: the claim stays only once the check answered (passed,
 * or a fault marked). A check that could not run, one the returned function
 * stops before it ended and a start that throws give it back at once, so the
 * next start runs the check. Row 011-375: while the check runs, the claim
 * names this process (`META_FULL_CHECK_HOLDER`); a daemon killed before the
 * answer leaves a claim the next daemon's start takes over.
 *
 * Review 0.1.329, B1 and S1: the claim and its return are C8's sliced
 * writes, each try waiting at most `BUSY_SLICE_MS` for a busy store and
 * tried again after `busyBackoffMs`, so the main thread is never held
 * longer. The returned function resolves once the claim is given back, or
 * after `RELEASE_WITHIN_MS`: the shutdown awaits it before the store closes.
 */
export function startFullCheck(context: FullCheckContext): () => Promise<void> {
  const owner = new FullCheckOwner(context);
  return () => owner.stop();
}

class FullCheckOwner {
  readonly #context: FullCheckContext;
  #stopped = false;
  #check: FullCheck | null = null;
  readonly #run: Promise<void>;

  constructor(context: FullCheckContext) {
    this.#context = context;
    this.#run = this.#start().catch((error: unknown) =>
      context.log(`full integrity check failed: ${String(error)}`),
    );
  }

  /** Stops the check; resolves once `#start` ended, its claim given back unless it answered. */
  async stop(): Promise<void> {
    this.#stopped = true;
    this.#check?.stop();
    await this.#run;
  }

  async #start(): Promise<void> {
    const { store, commonDir, now, log } = this.#context;
    let claim: Claim | null | undefined;
    try {
      claim = await slicedWrite(
        () => claimFullCheck(store, now()),
        () => this.#stopped,
      );
    } catch (error) {
      if (this.#context.storeFault?.(error) !== true) {
        log(`full integrity check not claimed: ${String(error)}`);
      }
      return;
    }
    if (claim === undefined || claim === null) return;
    // The check ended with an answer (passed, or a fault marked): its claim stays.
    let answered = false;
    try {
      // Stopped while the claim was taken: no check runs.
      if (this.#stopped) return;
      const run = this.#context.run ?? runFullCheck;
      // Row 011-391: the mark names the file checked, read before the check opens it.
      const file = storeFileOrNull(commonDir);
      this.#check = run(
        storePaths(commonDir).database,
        storeCheckLabel(commonDir),
        this.#context.nice,
      );
      const outcome = await this.#check.done;
      if ("ok" in outcome) {
        answered = true;
        log("full integrity check: ok");
      } else if ("problem" in outcome) {
        answered = true;
        failed(this.#context, file, { at: now(), problem: outcome.problem, found: "full-check" });
      } else {
        log(`full integrity check ${this.#stopped ? "stopped" : `did not run: ${outcome.unrun}`}`);
      }
    } finally {
      if (answered) await this.#settle(claim, keepClaim, "kept");
      else await this.#settle(claim, releaseClaim, "given back");
    }
  }

  /**
   * Writes `claim`'s end with `write`, waiting at most `RELEASE_WITHIN_MS`
   * for a busy store; never throws. A claim kept whose holder row stays is
   * taken over once this daemon is gone: one more check, never a missed one.
   */
  async #settle(
    claim: Claim,
    write: (store: Store, claim: Claim) => void,
    what: string,
  ): Promise<void> {
    const { store, log } = this.#context;
    const deadline = performance.now() + RELEASE_WITHIN_MS;
    try {
      const done = await slicedWrite(
        () => {
          write(store, claim);
          return true;
        },
        () => performance.now() >= deadline,
      );
      if (done !== true) {
        log(
          `full integrity check claim not ${what}: the store stayed busy for ${RELEASE_WITHIN_MS} ms`,
        );
      }
    } catch (error) {
      log(`full integrity check claim not ${what}: ${String(error)}`);
    }
  }
}

function failed(context: FullCheckContext, file: StoreFile | null, mark: StoreMark): void {
  try {
    markFault(context.commonDir, file, mark, DAEMON_MARK_WAIT_MS);
  } catch (error) {
    context.log(`could not mark the store: ${String(error)}`);
  }
  context.note(
    `the full integrity check of the store found a fault (${mark.problem}); every daemon on ` +
      "this store stops at its next heartbeat, and the next start moves the store aside and " +
      "starts a fresh one, so the stored results are lost",
  );
}
