import { availableParallelism } from "node:os";
import {
  backgroundCeiling,
  backlogShareSlots,
  DEFAULT_BACKGROUND_SHARE,
  isBackgroundShare,
} from "../capacity/background.js";
import {
  createPermitPool,
  defaultHostSlots,
  type PermitPool,
  type PoolLane,
  type PoolLease,
  type PoolRefusal,
  type PoolTierKind,
} from "../capacity/pool.js";
import type { WorktreeId } from "../types/common.js";
import type { CapacityOptions } from "./options.js";
import type { PoolWaits } from "./pool-wait.js";

/** The tier may not start yet: no permit it may take is free. */
export const WAIT_FOR_CAPACITY = "wait";

/**
 * A daemon whose tier the pool refused looks again at least this often, and
 * when one of its tiers ends (011 C10 as amended 2026-10-21, row 011-96).
 */
export const CAPACITY_RECHECK_MS = 2_000;

/**
 * A scheduler's side of the per-user pool (spec 001 D11 Capacity, task
 * 001-376). Only backlog and checkpoint tiers ask; an edit's tier runs at
 * `runner.tierSize` without asking. A pool that fails (its directory refused
 * or gone) costs no tier: the tier runs without a grant, as with no pool,
 * and one note says why until the pool works again. With `waits`, a tier
 * that names its lane waits for CPU there from its refusal to a grant in
 * that lane (`PoolWaits`, row 011-309).
 */
export class TierCapacity {
  readonly #pool: PermitPool;
  readonly #dir: string;
  readonly #note: (message: string) => void;
  readonly #waits: PoolWaits | null;
  readonly #backgroundShare: number;
  /** The most workers a backlog tier may get (`fullWidth`). */
  readonly #fullWidth: number;
  #failed: string | null = null;
  #refused = false;

  constructor(
    options: CapacityOptions,
    worktreeId: WorktreeId,
    note: (message: string) => void,
    waits: PoolWaits | null = null,
  ) {
    const { dir, refreshMs, hostSlots, project, host, backgroundShare, cpus, log } = options;
    this.#dir = dir;
    this.#note = note;
    this.#waits = waits;
    this.#backgroundShare = isBackgroundShare(backgroundShare)
      ? backgroundShare
      : DEFAULT_BACKGROUND_SHARE;
    const ceiling = backgroundCeiling(this.#backgroundShare, cpus ?? availableParallelism());
    const slots = Math.max(1, Math.floor(hostSlots ?? defaultHostSlots()));
    this.#fullWidth = Math.min(backlogShareSlots(ceiling, slots), project?.slots ?? Infinity);
    this.#pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId },
      ...(refreshMs === undefined ? {} : { refreshMs }),
      ...(hostSlots === undefined ? {} : { hostSlots }),
      ...(project === undefined ? {} : { project }),
      ...(host === undefined ? {} : { host }),
      ...(backgroundShare === undefined ? {} : { backgroundShare }),
      ...(cpus === undefined ? {} : { cpus }),
      ...(log === undefined ? {} : { log }),
    });
  }

  /**
   * The grant for a tier of `want` files that runs no fewer than `least`
   * workers (row 011-97); `null` when the pool failed and the tier runs
   * ungranted. A `backlog` tier's gate also counts the host's busy cores
   * (row 011-182). `waitsIn`, the scheduler's lane of a tier whose files
   * wait while it is refused: a refusal starts or goes on with that lane's
   * wait for CPU, a grant ends it (row 011-309). `refusalWaits` false: a
   * refusal starts no wait, as a batch's tier then goes on as an edit's,
   * but a grant still ends the lane's wait (review 0.1.413 B2).
   */
  take(
    want: number,
    lane: PoolLane = "fast",
    least = 1,
    kind: PoolTierKind = "checkpoint",
    waitsIn: string | null = null,
    refusalWaits = true,
  ): PoolLease | typeof WAIT_FOR_CAPACITY | null {
    try {
      const lease = this.#pool.acquire(want, lane, least, kind);
      this.#failed = null;
      if (lease === null) this.#refused = true;
      if (waitsIn !== null && (lease !== null || refusalWaits)) this.#told(waitsIn, lease !== null);
      return lease ?? WAIT_FOR_CAPACITY;
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      if (this.#failed !== reason) {
        this.#note(
          `the capacity pool in ${this.#dir} failed (${reason}); tiers run without a grant`,
        );
      }
      this.#failed = reason;
      return null;
    }
  }

  /**
   * Row 026-94: a returning run's look at `take` was refused; its wait under
   * `key` hears of the pool's gate from that look.
   */
  waitRefused(key: string): void {
    this.#told(key, false);
  }

  /**
   * Row 026-94: a returning run's wait under `key` ended, on a grant
   * (`granted` true) or with none (cancelled or a failed pool).
   */
  waitEnded(key: string, granted: boolean): void {
    if (this.#waits === null) return;
    if (granted) this.#waits.granted(key);
    else this.#waits.left(key);
  }

  /** `lane`'s wait for CPU hears of a look: refused, with what the pool read, or granted. */
  #told(lane: string, granted: boolean): void {
    if (this.#waits === null) return;
    if (granted) this.#waits.granted(lane);
    else {
      const gate = this.#pool.gate();
      if (gate !== null) this.#waits.refused(lane, gate);
    }
  }

  /**
   * Row 017-33 (gh-238): what the last look read against the background
   * ceiling (spec 021 D18): the busy CPUs the gate counted, `null` when it
   * read none, and the ceiling, the CPUs a background tier stays below.
   * Row 017-37: and why the last backlog look got nothing (`refusal`).
   * `null` before the first look.
   */
  backgroundGate(): {
    readonly busy: number | null;
    readonly limit: number;
    readonly refusal: PoolRefusal | null;
  } | null {
    const gate = this.#pool.gate();
    if (gate === null) return null;
    const limit = backgroundCeiling(this.#backgroundShare, gate.cpus);
    return { busy: gate.busyCores, limit, refusal: this.#pool.refusal() };
  }

  /**
   * The most workers a backlog tier may get: the workers the background
   * ceiling admits (spec 021 D18), its busy CPUs rounded up, which a
   * backlog tier's fair shares divide (row 011-424), or the slots, the
   * host's or the project's, when fewer. A backlog tier's wall budget is
   * scaled by its offer's share of it (row 011-418), so a tier offered all
   * of them is not cut.
   */
  fullWidth(): number {
    return this.#fullWidth;
  }

  /**
   * A tier was refused since the last call: its daemon is a waiter, and the
   * pump looks again within `CAPACITY_RECHECK_MS` (row 011-96).
   */
  refused(): boolean {
    const refused = this.#refused;
    this.#refused = false;
    return refused;
  }

  /**
   * A tier without a grant, an edit's, runs `workers` wide (row 011-98): the
   * daemon's mark states its CPU while it runs. It never waits; a pool that
   * fails costs it nothing. The function returned ends it.
   */
  running(workers: number): () => void {
    try {
      return this.#pool.running(workers);
    } catch {
      return () => {};
    }
  }

  /**
   * The grant a tier of `want` workers would get now, taking nothing (spec
   * 011 C4 step 5, task 001-366): what a backlog tier is budgeted at before
   * its files are picked. `want` when the pool fails, as `take` then runs
   * the tier ungranted.
   */
  offer(want: number, kind: PoolTierKind = "checkpoint"): number {
    try {
      return this.#pool.offer(want, "fast", kind);
    } catch {
      return want;
    }
  }

  /**
   * A lane's wait for quiet holds `files` backlog files and ends soon (row
   * 011-424): the pool mark states them as demand, with no grant; 0 ends
   * it. It never throws: a mark that cannot be written states nothing.
   */
  expectBacklog(files: number): void {
    this.#pool.expectBacklog(files);
  }

  close(): void {
    this.#waits?.close();
    this.#pool.close();
  }
}

/**
 * The pool's kind of a granted tier (011 C10 Size as amended 2026-10-24, row
 * 011-182): while a `squeal run --all` checkpoint is open, a tier that holds
 * a file it requested is the checkpoint's, and so is the offer before the
 * pick; any other is the backlog's, whose gate also counts the host's busy
 * cores against the background ceiling. A named wait's batch tier (`batch`,
 * C15) takes the checkpoint's slot-based gate too: spec 021 D18 keeps named
 * waits outside the ceiling (row 011-412).
 */
export function poolKind(
  open: { readonly explicit: boolean } | null,
  picked?: readonly { readonly checkpointId: string | null }[],
  batch = false,
): PoolTierKind {
  if (batch) return "checkpoint";
  if (open?.explicit !== true) return "backlog";
  const runsIt = picked === undefined || picked.some((p) => p.checkpointId !== null);
  return runsIt ? "checkpoint" : "backlog";
}

/**
 * A backlog tier's pool lease under its runner's width (task 001-366):
 * `startTier` keeps the workers of the files that start, at most `width`, so
 * a node:test tier of 9 files run 4 wide holds and states a demand of 4.
 */
export function widthLease(lease: PoolLease, width: number): PoolLease {
  return {
    get grant() {
      return lease.grant;
    },
    get permits() {
      return lease.permits;
    },
    shrinkTo: (files) => lease.shrinkTo(Math.min(files, width)),
    release: () => lease.release(),
  };
}

/**
 * A slow tier's pool lease counted in files: `startTier` keeps the workers
 * of the files that start, `perFile` (`slow.maxWorkers`) each.
 */
export function perFileLease(lease: PoolLease, perFile: number): PoolLease {
  return {
    get grant() {
      return lease.grant;
    },
    get permits() {
      return lease.permits;
    },
    shrinkTo: (files) => lease.shrinkTo(files * perFile),
    release: () => lease.release(),
  };
}
