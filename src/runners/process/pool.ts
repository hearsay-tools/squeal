import type { GroupProcess, ProcessExit } from "./group.js";

/** SIGKILL follows SIGTERM after this long (001 D12). */
export const KILL_GRACE_MS = 2_000;

export interface ProcessPoolSlots<Slot> {
  /** Acquires a slot; resolves `null` when `signal` aborts the wait. */
  acquire(signal: AbortSignal): Promise<Slot | null>;
  release(slot: Slot): void;
}

export interface ProcessPoolOptions<Unit, Slot = undefined> {
  readonly units: readonly Unit[];
  /** Starts one unit's process; runs under `slot` when `slots` is set. */
  start(unit: Unit, slot: Slot): GroupProcess;
  /** Called in the exit's turn, with `signalled = expired || cancelled`. */
  ended?(unit: Unit, exit: ProcessExit, signalled: boolean): void | Promise<void>;
  /** Called in `finally` for every unit passed to `start`, before releasing its slot. */
  cleanup?(unit: Unit): void;
  /** Called for each running unit right before SIGTERM on a deadline or stop. */
  beforeSignal?(unit: Unit): void;
  /** Optional shared slot pool; each unit holds a slot across `start`, exit and `ended`. */
  readonly slots?: ProcessPoolSlots<Slot> | undefined;
  /** Stops starting further units once it returns `false` (e.g. a removed log folder). */
  shouldContinue?(): boolean;
  /** Deadline for the whole pool in ms; `null` for none. */
  readonly timeoutMs: number | null;
  /** External stop signal (`squeal stop`). */
  readonly signal?: AbortSignal | undefined;
  /** Units running at once; defaults to `units.length`. */
  readonly concurrency?: number | undefined;
  /** SIGKILL grace after SIGTERM; defaults to `KILL_GRACE_MS`. */
  readonly killGraceMs?: number | undefined;
}

export interface ProcessPoolResult {
  readonly expired: boolean;
  readonly cancelled: boolean;
}

/**
 * Runs `units` through bounded workers, each starting one process group under
 * an optional shared slot. On `timeoutMs` or `signal`, aborts slot waits,
 * calls `beforeSignal` for each running unit, sends SIGTERM and escalates to
 * SIGKILL after `killGraceMs`. Clears all timers and listeners in `finally`.
 */
export async function runProcessPool<Unit, Slot = undefined>(
  options: ProcessPoolOptions<Unit, Slot>,
): Promise<ProcessPoolResult> {
  const { slots, shouldContinue } = options;
  const grace = options.killGraceMs ?? KILL_GRACE_MS;
  const running = new Map<Unit, GroupProcess>();
  let expired = false;
  let cancelled = false;
  let signalling = false;
  const timers: NodeJS.Timeout[] = [];
  const stopping = new AbortController();

  const signalRunning = () => {
    if (signalling) return;
    signalling = true;
    stopping.abort();
    for (const [unit, proc] of running) {
      options.beforeSignal?.(unit);
      proc.kill("SIGTERM");
    }
    timers.push(
      setTimeout(() => {
        for (const proc of running.values()) proc.kill("SIGKILL");
      }, grace),
    );
  };

  const onAbort = () => {
    cancelled = true;
    signalRunning();
  };

  if (options.signal?.aborted === true) {
    cancelled = true;
    stopping.abort();
  } else {
    options.signal?.addEventListener("abort", onAbort, { once: true });
    if (options.timeoutMs !== null) {
      timers.push(
        setTimeout(() => {
          expired = true;
          signalRunning();
        }, options.timeoutMs),
      );
    }
  }

  const keepGoing = () => !expired && !cancelled && (shouldContinue?.() ?? true);
  const queue = [...options.units];
  const worker = async () => {
    for (let unit = queue.shift(); unit !== undefined && keepGoing(); unit = queue.shift()) {
      const acquired = slots === undefined ? undefined : await slots.acquire(stopping.signal);
      if (slots !== undefined && acquired === null) break;
      const slot = acquired as Slot;
      try {
        if (!keepGoing()) break;
        try {
          const proc = options.start(unit, slot);
          running.set(unit, proc);
          let exit: ProcessExit;
          let signalled: boolean;
          try {
            exit = await proc.exited;
            // Runs in the exit's own turn: a stop or deadline flag set by now signalled this process.
            signalled = expired || cancelled;
          } finally {
            running.delete(unit);
          }
          await options.ended?.(unit, exit, signalled);
        } finally {
          options.cleanup?.(unit);
        }
      } finally {
        if (slots !== undefined) slots.release(slot);
      }
    }
  };

  const width =
    queue.length === 0
      ? 0
      : Math.max(1, Math.min(options.concurrency ?? queue.length, queue.length));
  try {
    await Promise.all(Array.from({ length: width }, worker));
  } finally {
    stopping.abort();
    for (const timer of timers) clearTimeout(timer);
    options.signal?.removeEventListener("abort", onAbort);
  }
  return { expired, cancelled };
}
