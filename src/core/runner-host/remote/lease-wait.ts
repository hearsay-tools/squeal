import type { AbsolutePath, EpochMs } from "../../types/common.js";
import { clockOf } from "./lease.js";
import { readMachines } from "./machines-store.js";
import { maxLeasesOf } from "./pools.js";
import type { Liveness } from "./prune-unused.js";
import { slotsOf } from "./slot-lease.js";

/*
 * Spec 026 D21.3 (row 026-54): a stack that waits for a lease. Nothing
 * waits inside a call: a timer the exit stops reads the registry every
 * few seconds, without its lock, and says when a pool the last walk found
 * full shows room, or an unavailable one may be tried again, no sooner
 * than a minute after it was (`UNAVAILABLE_RETRY_MS`). The router then
 * walks; its claim, under the lock, decides.
 */

/** D21.3: how often a waiting stack reads the registry. */
export const LEASE_RETRY_MS = 5_000;
/** D21.3: an unavailable pool is tried again no sooner than this after it was. */
export const UNAVAILABLE_RETRY_MS = 60_000;

/** What a look at the registry reads. */
export interface RoomContext {
  readonly env: NodeJS.ProcessEnv;
  readonly now: () => number;
  /** The claimant's scope (`ownerOf`). */
  readonly scope: string;
  readonly daemonLive?: (root: AbsolutePath) => Liveness;
}

/**
 * Whether capped pool `pool` shows room now: its unexpired slot records
 * number fewer than its cap as `remote.json` says it now (`loaded` when it
 * cannot). Read without the registry lock; a file that cannot be read
 * shows none.
 */
export function poolHasRoom(context: RoomContext, pool: string, loaded: number | undefined) {
  const cap = maxLeasesOf(context.env, pool, loaded);
  if (cap === undefined) return true;
  let machines: ReturnType<typeof readMachines>["machines"];
  try {
    ({ machines } = readMachines(context.env));
  } catch {
    return false;
  }
  const clock = clockOf(
    {
      env: context.env,
      at: context.now() as EpochMs,
      ...(context.daemonLive === undefined ? {} : { daemonLive: context.daemonLive }),
    },
    context.scope,
  );
  return slotsOf(machines, pool, clock).length < cap;
}

/** A pool a waiting stack watches, as the last walk left it. */
export type Waited =
  | { readonly kind: "full"; readonly maxLeases: number | undefined }
  | { readonly kind: "unavailable" };

/**
 * D21.3: the pools a waiting stack watches and when each unavailable one
 * was last tried. `retryable` says whether one may be tried now.
 */
export class LeaseWatch {
  readonly #waited = new Map<string, Waited>();
  readonly #triedAt = new Map<string, number>();

  constructor(readonly context: RoomContext) {}

  /** A walk starts: the pools it passes are watched afresh; unavailable times stay. */
  reset(): void {
    this.#waited.clear();
  }

  full(pool: string, maxLeases: number | undefined): void {
    this.#waited.set(pool, { kind: "full", maxLeases });
  }

  /** `pool` was unavailable: tried now, or passed untried while it rests (`tried` false). */
  unavailable(pool: string, tried = true): void {
    this.#waited.set(pool, { kind: "unavailable" });
    if (tried) this.#triedAt.set(pool, this.context.now());
  }

  /** Whether `pool` was found unavailable less than a minute ago, so a walk passes it untried. */
  resting(pool: string): boolean {
    const at = this.#triedAt.get(pool);
    return at !== undefined && this.context.now() - at < UNAVAILABLE_RETRY_MS;
  }

  /** Whether a pool watched shows room now, or an unavailable one may be tried again. */
  room(): boolean {
    for (const [pool, waited] of this.#waited) {
      if (waited.kind === "unavailable" ? !this.resting(pool) : this.#hasRoom(pool, waited)) {
        return true;
      }
    }
    return false;
  }

  #hasRoom(pool: string, waited: Waited & { kind: "full" }): boolean {
    return poolHasRoom(this.context, pool, waited.maxLeases);
  }
}

/**
 * What one walk passed: each pool and why (`passing`, D23.1), and each
 * pool's state as the waiting line names it (`waits`, D21.3).
 */
export class Passes {
  readonly passing: string[] = [];
  readonly waits: string[] = [];

  constructor(private readonly watch: LeaseWatch) {}

  pass(why: string, wait: string): void {
    this.passing.push(why);
    this.waits.push(wait);
  }

  /** `pool` was unavailable: watched; tried now, it rests a minute (`tried` false: it rests already). */
  unavailable(pool: string, why: string, tried = true): void {
    this.pass(why, `${pool} unreachable`);
    this.watch.unavailable(pool, tried);
  }
}

/** A repeating look the exit stops: `look` runs every `everyMs`, one at a time. */
export interface Retry {
  /** Starts the looks unless they run, or `signal` is aborted. */
  start(look: () => Promise<void>): void;
  stop(): void;
  /** Whether the looks run. */
  running(): boolean;
  /** The look in flight, so the exit waits for it. */
  inFlight(): Promise<void>;
}

export function retryTimer(
  everyMs: number,
  signal: AbortSignal,
  log: (line: string) => void,
): Retry {
  let timer: NodeJS.Timeout | null = null;
  let looking: Promise<void> | null = null;
  const stop = () => {
    if (timer !== null) clearInterval(timer);
    timer = null;
  };
  signal.addEventListener("abort", stop, { once: true });
  return {
    start(look) {
      if (timer !== null || signal.aborted) return;
      timer = setInterval(() => {
        if (looking !== null || signal.aborted) return;
        looking = look()
          .catch((error: unknown) => log(`waiting for a lease: ${String(error)}`))
          .finally(() => {
            looking = null;
          });
      }, everyMs);
      timer.unref();
    },
    stop,
    running: () => timer !== null,
    inFlight: () => looking ?? Promise.resolve(),
  };
}
