import { FeedDeliveredRow } from "../presence/events.js";
import type { SchedulerOptions } from "../scheduler/options.js";
import { createScheduler } from "../scheduler/scheduler.js";
import { type BusyWaits, busyBackoffMs } from "../store/busy.js";
import { isBusy } from "../store/connection.js";
import type { Scheduler, SchedulerCloseOptions } from "../types/scheduler.js";
import type { WatcherBackend } from "../types/watcher.js";
import type { BatchRetry } from "../watcher/batch-retry.js";
import { type ChangeFeed, createChangeFeed, type WatcherTimings } from "../watcher/change-feed.js";
import { readHead } from "./head.js";

export interface DaemonLoopOptions
  extends Omit<SchedulerOptions, "head" | "onExtraFiles" | "passes"> {
  /**
   * Errors of the change feed and of background scheduler work. With
   * `busyWaits`, a pass that failed on a busy store is retried instead
   * (task 001-422), and its episode's note goes to `busyWaits`.
   */
  readonly onError: (error: Error) => void;
  /** The backend reported lost events; a full reconciliation follows (D12). */
  readonly onDropped?: (reason: string) => void;
  /** Defaults to the backend for `process.platform`. */
  readonly backend?: WatcherBackend;
  readonly timings?: Partial<WatcherTimings>;
  /**
   * Called once each batch's revision, if any, is stored: the code pass's
   * nudge (spec 015 D4). It must not wait, so the feed's next batch is not
   * held back.
   */
  readonly afterBatch?: () => void;
}

/** A worktree's watcher feeding its scheduler. Task 001-30 runs one per daemon. */
export interface DaemonLoop {
  readonly scheduler: Scheduler;
  /**
   * Starts the scheduler (baseline), then the change feed, and resolves once
   * the feed's start pass went through the scheduler: `true` when its batch,
   * or its retry's, was delivered (its revision, if any, stored); `false`
   * when the pass failed for good or a close came first.
   */
  start(): Promise<boolean>;
  /**
   * Row 025-52 (spec 025 D16): resolves once the feed watches and its start
   * pass is queued, before that pass waits for the scheduler's lock (a dormant
   * listing's apply turn may hold it for seconds). Rejects as `start` does
   * when the start failed before; a close first resolves it.
   */
  watching(): Promise<void>;
  /**
   * Queues a reconciliation pass and resolves once its revision, if any, is
   * stored (`status --wait`, lessons defect 30). Before `start`, resolves at once.
   */
  reconcile(): Promise<void>;
  /**
   * Stops the change feed, then the scheduler after its tiers in flight.
   * Leaves the runner open. With `cancel` (`squeal stop`), the scheduler
   * cancels those tiers at once, under a close already begun too (D10, task
   * 001-367). Once begun, every call returns the same close.
   */
  close(options?: SchedulerCloseOptions): Promise<void>;
}

/**
 * Glue between the change feed and the scheduler.
 *
 * Every `CandidateBatch` goes to `Scheduler.handleBatch`, one at a time: the
 * feed delivers the next batch only after the previous one's promise settled,
 * and the scheduler serializes batches with its own work, so `reconcile`
 * never overlaps on the stat cache. `handleBatch` settles once the revision
 * is stored, never behind a running tier (D2), so the next batch is not held
 * back either. The scheduler starts first, so the feed starts with the stat
 * cache's paths and the extra files the baseline found (gitignored closure
 * paths and the installed lockfile, D2); later additions go to
 * `ChangeFeed.setExtraFiles`. The feed's own start reconciliation catches
 * what changed while the baseline ran; `watching` comes before it is
 * applied, `start` after (row 025-52). A `run --all` plans only after a pass
 * that started after it was delivered (row 011-198): a lagging feed delays
 * it, and a failed or closed one gives it no checkpoint at an older revision.
 * Each delivered batch's start goes to the store for status (row 011-200),
 * after the batch and outside the feed's queue.
 */
export function createDaemonLoop(options: DaemonLoopOptions): DaemonLoop {
  const { onDropped, backend, timings, afterBatch, ...rest } = options;
  const clock = options.clock;
  let feed: ChangeFeed | null = null;
  let closing: Promise<void> | null = null;
  const deliveredRow = new FeedDeliveredRow(options.store, options.worktreeId, options.onError);
  const watched = settler();
  const scheduler = createScheduler({
    ...rest,
    head: () => readHead(options.root),
    onExtraFiles: (paths) => {
      // Not awaited: called from inside a batch, and the feed runs the update after it.
      feed?.setExtraFiles(paths).catch((error: unknown) => options.onError(toError(error)));
    },
    passes: {
      started: () => feed?.passesStarted ?? 0,
      pass: async () => {
        await feed?.reconcile("interval");
      },
      deliveredPass: () => feed?.deliveredPass ?? null,
    },
  });

  return {
    scheduler,
    async start() {
      try {
        return await startLoop();
      } catch (error) {
        watched.fail(error);
        throw error;
      } finally {
        // A close first, or a start that never reached the feed's pass: nothing to wait for.
        watched.done();
      }
    },
    watching: () => watched.promise,
    async reconcile() {
      await feed?.reconcile("interval");
    },
    close(options = {}) {
      // The scheduler's close is one promise: this one's sync part cancels, the one below waits.
      if (options.cancel === true) scheduler.close(options).catch(() => {});
      closing ??= (async () => {
        await feed?.close();
        await scheduler.close();
      })();
      return closing;
    },
  };

  async function startLoop(): Promise<boolean> {
    await scheduler.start();
    // A stop during the start (task 001-367): no feed is left for the close to miss.
    if (closing !== null) return false;
    const started = createChangeFeed({
      root: options.root,
      onBatch: async (batch) => {
        await scheduler.handleBatch(batch);
        afterBatch?.();
      },
      onError: options.onError,
      ...(options.busyWaits === undefined
        ? {}
        : { retry: passRetry(scheduler, options.busyWaits) }),
      ...(onDropped === undefined ? {} : { onDropped }),
      ...(backend === undefined ? {} : { backend }),
      ...(timings === undefined ? {} : { timings }),
      trackedPaths: () => scheduler.trackedPaths(),
      extraFiles: scheduler.extraFiles(),
      ...(clock === undefined ? {} : { now: () => clock.now() }),
      onDelivered: (startedAt) => {
        setImmediate(() => {
          if (closing === null) deliveredRow.record(startedAt);
        });
      },
    });
    feed = started;
    await started.startWatching();
    if (closing !== null) return false;
    // Row 025-52: the start pass is queued here, so a later pass (a named wait's) queues behind it.
    const before = started.passesStarted;
    const pass = started.reconcile("interval");
    watched.done();
    await pass;
    // A batch a close met inside the scheduler counts as delivered; the start pass did not land.
    return closing === null && (started.deliveredPass?.number ?? 0) > before;
  }
}

/** A promise settled once, by `done` or `fail`; later calls do nothing. */
function settler() {
  let resolve: () => void = () => {};
  let reject: (error: unknown) => void = () => {};
  const promise = new Promise<void>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  // Its rejection is `start`'s too, which its caller handles.
  promise.catch(() => {});
  return { promise, done: () => resolve(), fail: (error: unknown) => reject(error) };
}

/** The pass's key in `BusyWaits`. */
const PASS = "pass";

/**
 * Task 001-422: a batch that failed on a busy store is retried as a pass at
 * once, then with `busyBackoffMs`. What it stored once it landed, a revision
 * or none, is what the episode's note names.
 */
function passRetry(scheduler: Scheduler, waits: BusyWaits): BatchRetry {
  let before: number | null = null;
  return {
    accepts: (error) => {
      if (!isBusy(error)) return false;
      before ??= scheduler.status().revision;
      waits.waiting(PASS);
      return true;
    },
    delayMs: busyBackoffMs,
    ran: () => {
      const revision = scheduler.status().revision;
      const stored = before !== null && revision !== before;
      before = null;
      waits.ran(PASS, stored ? `revision ${revision}` : "a reconciliation pass");
    },
  };
}

function toError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}
