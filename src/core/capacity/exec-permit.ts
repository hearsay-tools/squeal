import { join } from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { currentUid, preparePrivateDir } from "../daemon/paths.js";
import { takePermit } from "../slow/slot.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import { createTreeCpu, gatedCores, gatedPermits, type TreeCpu } from "./cores.js";
import {
  clearExecMark,
  type ExecMarkInfo,
  execMarkId,
  type PoolMark,
  readMarks,
  writeExecMark,
} from "./marks.js";
import { defaultHostSlots, MARK_REFRESH_MS, poolPermitFile } from "./pool.js";
import { heldPoolPermits } from "./pool-holders.js";

/*
 * Spec 030 D5 (row 030-01): a local `squeal exec` or `squeal hold` command
 * takes 1 permit of the user's host pool (`LockFilePool`'s `pool.<i>.lock`
 * files, `capacity.hostSlots`), with a mark of its own beside the daemons'.
 *
 * - Its mark is `pool.mark.exec.<sha256(token)[:16]>`, id `execMarkId`:
 *   the worktree daemon's mark stays its own, and every daemon and sibling
 *   command reads it (`readMarks`).
 * - Until its tree's first CPU sample the mark states `initialExecCores`,
 *   half the slots, so 8 commands started in one second cannot all pass the
 *   gate before any of them is measured. Measured cores replace it.
 * - The gate is strict: the fresh marks' cores below `hostSlots`, with no
 *   grants bypass. One start at a time reads the marks, takes a permit and
 *   writes its mark, under a short-lived lock file in the pool's directory.
 * - A command the gate refuses marks itself a waiter (want 1, grant 0, since
 *   when), so the daemons leave it a permit at their next look, and looks
 *   again every `EXEC_PERMIT_POLL_MS` for at most `EXEC_PERMIT_WAIT_MS`. The
 *   oldest waiting command goes first. A refusal names the marks that hold
 *   the CPUs or permits.
 * - The OS returns the permit when its holder dies however it dies; its
 *   mark stops counting 30 s after its last refresh.
 */

/** How long a command waits for a permit before it is refused (spec 030 D5.4, built in). */
export const EXEC_PERMIT_WAIT_MS = 120_000;

/** How often a waiting command looks again: the daemon's own recheck (`CAPACITY_RECHECK_MS`). */
export const EXEC_PERMIT_POLL_MS = 2_000;

/** The wait status is reported at once and again at most this often (spec 030 D5.4). */
export const EXEC_WAIT_STATUS_MS = 15_000;

/** The lock that serializes starts: read the marks, take a permit, write the mark. */
export const EXEC_GATE_FILE = "pool.exec-gate.lock";

/** How long one look waits for another start's gate lock before it counts as refused. */
const GATE_WAIT_MS = 1_000;
const GATE_RETRY_MS = 5;

/** The cores a command's mark states before its first sample: `max(1, floor(hostSlots / 2))` (D5.3). */
export function initialExecCores(hostSlots: number): number {
  return Math.max(1, Math.floor(hostSlots / 2));
}

export interface ExecPermitOptions {
  /** The pool's directory, `slowSlotDir()`. */
  readonly dir: AbsolutePath;
  /** The hold's token; it names the mark file. */
  readonly token: string;
  readonly worktreeId: WorktreeId;
  /** The command, for `squeal ps` (D6). */
  readonly command: string;
  /** `capacity.hostSlots`. Default `defaultHostSlots()`. */
  readonly hostSlots?: number;
  /** The permit's holder. Default this process, the command's parent. */
  readonly pid?: number;
  /** The uid the directory must belong to. Default this process's. */
  readonly uid?: number;
  /** This process's tree, the command included. Default under `/proc`; `null` keeps the initial cores. */
  readonly cores?: TreeCpu | null;
  readonly signal?: AbortSignal;
  /** Called at the first refused look and again at most every `statusEveryMs` while waiting. */
  readonly onWait?: (status: ExecPermitWait) => void;
  /** Called when a mark refresh cannot be written; the next refresh writes it again. */
  readonly log?: (line: string) => void;
  readonly now?: () => number;
  /** Tests only: `EXEC_PERMIT_WAIT_MS`, `EXEC_PERMIT_POLL_MS`, `MARK_REFRESH_MS`, `EXEC_WAIT_STATUS_MS`. */
  readonly waitMs?: number;
  readonly pollMs?: number;
  readonly refreshMs?: number;
  readonly statusEveryMs?: number;
}

/** A holder discovered directly from a locked `pool.<i>.lock` file when no fresh mark explains it. */
export interface ExecPermitLockHolder {
  readonly file: string;
  readonly permitIndex: number;
  readonly pid?: number;
  readonly worktreeId?: WorktreeId;
  readonly since?: number;
  readonly unknown?: true;
}

/** One other holder in the pool: a daemon's or another command's fresh mark, or a held lock file. */
export interface ExecPermitBlocker {
  readonly id: string;
  readonly grant: number;
  /** Its measured or assumed cores; absent from a mark that states none (its grant counts). */
  readonly cores?: number;
  readonly exec?: ExecMarkInfo;
  /** Present when the blocker comes from a locked `pool.<i>.lock` whose mark is stale or absent. */
  readonly lock?: ExecPermitLockHolder;
}

export interface ExecPermitWait {
  /** The marked cores the gate counted at the last look. */
  readonly markedCores: number;
  readonly hostSlots: number;
  readonly waitedMs: number;
  readonly waitMs: number;
  readonly blockers: readonly ExecPermitBlocker[];
}

export interface ExecPermit {
  /** The `pool.<i>.lock` held. */
  readonly permitIndex: number;
  /** The cores the mark states now: measured, or the initial assumption before the first sample. */
  readonly cores: number;
  /** Measures the tree and rewrites the mark; the timer calls it every `refreshMs`. */
  refresh(): void;
  /** Idempotent: clears the mark and returns the permit. The signal's abort calls it too. */
  release(): void;
}

export type ExecPermitResult =
  | { readonly kind: "granted"; readonly permit: ExecPermit }
  | ({ readonly kind: "refused"; readonly reason: "timeout" | "aborted" } & ExecPermitWait);

/** Waits up to `waitMs` for 1 permit of the host pool (spec 030 D5). Never throws for a full pool. */
export async function acquireExecPermit(options: ExecPermitOptions): Promise<ExecPermitResult> {
  const hostSlots = Math.max(1, Math.floor(options.hostSlots ?? defaultHostSlots()));
  const now = options.now ?? Date.now;
  const waitMs = options.waitMs ?? EXEC_PERMIT_WAIT_MS;
  const pollMs = options.pollMs ?? EXEC_PERMIT_POLL_MS;
  const statusEveryMs = options.statusEveryMs ?? EXEC_WAIT_STATUS_MS;
  preparePrivateDir(options.dir, options.uid ?? currentUid(), "capacity pool directory");
  const look = new Look(options, hostSlots);
  const started = now();
  let reported: number | null = null;
  try {
    for (;;) {
      if (aborted(options.signal)) return look.refusal("aborted", now() - started, waitMs);
      const granted = await look.tryTake(started);
      // Aborted while it waited for the gate lock: the next pass refuses.
      if (granted !== null && aborted(options.signal)) granted.release();
      else if (granted !== null) return { kind: "granted", permit: granted };
      const waited = now() - started;
      if (waited >= waitMs) return look.refusal("timeout", waited, waitMs);
      look.markWaiter(started);
      if (reported === null || now() - reported >= statusEveryMs) {
        reported = now();
        options.onWait?.(look.status(waited, waitMs));
      }
      await sleep(Math.min(pollMs, Math.max(1, waitMs - waited)), options.signal);
    }
  } catch (error) {
    look.clear();
    throw error;
  }
}

/** One command's looks at the pool, from its first to its grant or refusal. */
class Look {
  readonly #options: ExecPermitOptions;
  readonly #hostSlots: number;
  readonly #id: string;
  readonly #info: ExecMarkInfo;
  #marks: readonly PoolMark[] = [];
  #markedCores = 0;

  constructor(options: ExecPermitOptions, hostSlots: number) {
    this.#options = options;
    this.#hostSlots = hostSlots;
    this.#id = execMarkId(options.token);
    this.#info = {
      pid: options.pid ?? process.pid,
      permitIndex: null,
      worktreeId: options.worktreeId,
      command: options.command,
    };
  }

  /** One look under the gate lock: the permit, its mark written, or `null`. */
  async tryTake(since: number): Promise<ExecPermit | null> {
    const { dir } = this.#options;
    const gate = await takeGate(dir, this.#info);
    if (gate === null) return null;
    try {
      this.#marks = readMarks(dir, this.#id, (this.#options.now ?? Date.now)());
      this.#markedCores = gatedCores(this.#marks, 0);
      if (this.#olderWaiter(since)) return null;
      const strict = { busy: null, ceiling: this.#hostSlots };
      if (gatedPermits(this.#marks, { cores: 0, grant: 0 }, this.#hostSlots, 1, strict) < 1)
        return null;
      const taken = this.#takeFree();
      if (taken === null) return null;
      try {
        return new HeldPermit(
          this.#options,
          this.#hostSlots,
          {
            ...this.#info,
            permitIndex: taken.index,
          },
          taken.db,
        );
      } catch (error) {
        taken.db.close();
        throw error;
      }
    } finally {
      gate.close();
    }
  }

  /** Refreshes the waiter's mark: the daemons leave it a permit at their next look. */
  markWaiter(since: number): void {
    const mark = { id: this.#id, want: 1, grant: 0, since, cores: 0, background: 0 };
    writeExecMark(this.#options.dir, this.#options.token, { ...mark, exec: this.#info });
  }

  clear(): void {
    clearExecMark(this.#options.dir, this.#options.token);
  }

  status(waitedMs: number, waitMs: number): ExecPermitWait {
    const markBlockers: ExecPermitBlocker[] = this.#marks
      .filter((m) => m.grant > 0 || (m.cores ?? 0) > 0)
      .map((m) => ({
        id: m.id,
        grant: m.grant,
        ...(m.cores === undefined ? {} : { cores: m.cores }),
        ...(m.exec === undefined ? {} : { exec: m.exec }),
      }));
    const lockBlockers = this.#unmarkedLockBlockers(markBlockers);
    return {
      markedCores: this.#markedCores,
      hostSlots: this.#hostSlots,
      waitedMs,
      waitMs,
      blockers: [...markBlockers, ...lockBlockers],
    };
  }

  /**
   * Review 0.1.775 B2: supplements fresh-mark blockers with currently locked
   * `pool.<i>.lock` files whose holder has no fresh mark (for example a stopped
   * daemon after mark TTL expiry, or an unreadable lock file).
   */
  #unmarkedLockBlockers(markBlockers: readonly ExecPermitBlocker[]): ExecPermitBlocker[] {
    const daemonGrants = new Map<string, number>();
    for (const m of markBlockers) {
      if (m.exec === undefined && m.grant > 0) {
        daemonGrants.set(m.id, (daemonGrants.get(m.id) ?? 0) + m.grant);
      }
    }
    const extra: ExecPermitBlocker[] = [];
    for (const held of heldPoolPermits(this.#options.dir, this.#hostSlots)) {
      if (held.record.kind === "holder") {
        const { pid, worktreeId, since } = held.record;
        const execMatch = markBlockers.some(
          (m) =>
            m.exec !== undefined &&
            (m.exec.permitIndex === held.permitIndex ||
              (m.exec.pid === pid && m.exec.worktreeId === worktreeId)),
        );
        if (execMatch) continue;
        const remaining = daemonGrants.get(worktreeId) ?? 0;
        if (remaining > 0) {
          daemonGrants.set(worktreeId, remaining - 1);
          continue;
        }
        extra.push({
          id: worktreeId,
          grant: 1,
          lock: { file: held.file, permitIndex: held.permitIndex, pid, worktreeId, since },
        });
      } else {
        extra.push({
          id: `unknown:${held.file}`,
          grant: 1,
          lock: { file: held.file, permitIndex: held.permitIndex, unknown: true },
        });
      }
    }
    return extra;
  }

  refusal(reason: "timeout" | "aborted", waitedMs: number, waitMs: number): ExecPermitResult {
    this.clear();
    return { kind: "refused", reason, ...this.status(waitedMs, waitMs) };
  }

  /** Another command has waited longer (ties by id): it takes the next permit. */
  #olderWaiter(since: number): boolean {
    return this.#marks.some(
      (m) =>
        m.exec !== undefined &&
        m.grant === 0 &&
        m.want > 0 &&
        m.since !== null &&
        (m.since < since || (m.since === since && m.id < this.#id)),
    );
  }

  #takeFree(): { readonly index: number; readonly db: DatabaseSync } | null {
    const owner = { pid: this.#info.pid, worktreeId: this.#info.worktreeId };
    for (let index = 0; index < this.#hostSlots; index++) {
      const db = takePermit(join(this.#options.dir, poolPermitFile(index)), owner);
      if (db !== null) return { index, db };
    }
    return null;
  }
}

class HeldPermit implements ExecPermit {
  readonly #options: ExecPermitOptions;
  readonly #info: ExecMarkInfo;
  readonly #initial: number;
  readonly #tree: TreeCpu | null;
  #db: DatabaseSync | null;
  #measured: number | null = null;
  #timer: NodeJS.Timeout | null;
  readonly #onAbort = () => this.release();

  constructor(options: ExecPermitOptions, hostSlots: number, info: ExecMarkInfo, db: DatabaseSync) {
    this.#options = options;
    this.#info = info;
    this.#initial = initialExecCores(hostSlots);
    this.#db = db;
    this.#tree = options.cores === undefined ? createTreeCpu() : options.cores;
    // The first window starts now: the next read measures the command's tree.
    this.#tree?.reset();
    this.#tree?.read();
    this.#write();
    this.#timer = setInterval(() => this.refresh(), options.refreshMs ?? MARK_REFRESH_MS);
    this.#timer.unref();
    options.signal?.addEventListener("abort", this.#onAbort, { once: true });
  }

  get permitIndex(): number {
    return this.#info.permitIndex ?? 0;
  }

  get cores(): number {
    return this.#measured ?? this.#initial;
  }

  refresh(): void {
    if (this.#db === null) return;
    this.#measured = this.#tree?.read() ?? this.#measured;
    try {
      this.#write();
    } catch (error) {
      this.#options.log?.(`squeal: exec permit mark not refreshed: ${String(error)}`);
    }
  }

  release(): void {
    if (this.#db === null) return;
    const db = this.#db;
    this.#db = null;
    if (this.#timer !== null) clearInterval(this.#timer);
    this.#timer = null;
    this.#options.signal?.removeEventListener("abort", this.#onAbort);
    try {
      clearExecMark(this.#options.dir, this.#options.token);
    } finally {
      db.close();
    }
  }

  #write(): void {
    const mark: PoolMark = {
      id: execMarkId(this.#options.token),
      want: 1,
      grant: 1,
      since: null,
      cores: this.cores,
      background: 0,
      exec: this.#info,
    };
    writeExecMark(this.#options.dir, this.#options.token, mark);
  }
}

/** The start lock, held for one look; `null` when another start keeps it past `GATE_WAIT_MS`. */
async function takeGate(dir: AbsolutePath, info: ExecMarkInfo): Promise<DatabaseSync | null> {
  const path = join(dir, EXEC_GATE_FILE);
  const owner = { pid: info.pid, worktreeId: info.worktreeId };
  const deadline = Date.now() + GATE_WAIT_MS;
  for (;;) {
    const db = takePermit(path, owner);
    if (db !== null || Date.now() >= deadline) return db;
    await sleep(GATE_RETRY_MS, undefined);
  }
}

/** A function, so the compiler does not keep an earlier read's narrowing across an `await`. */
function aborted(signal: AbortSignal | undefined): boolean {
  return signal?.aborted === true;
}

function sleep(ms: number, signal: AbortSignal | undefined): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(done, ms);
    function done() {
      clearTimeout(timer);
      signal?.removeEventListener("abort", done);
      resolve();
    }
    signal?.addEventListener("abort", done, { once: true });
  });
}
