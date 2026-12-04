import { existsSync } from "node:fs";
import type { ObjectFormat } from "../../hash/blob.js";
import { testFileId } from "../../keys/reverse-index.js";
import { BUSY_SLICE_MS, busyBackoffMs } from "../../store/busy.js";
import { isBusy, withBusySlice } from "../../store/connection.js";
import { withWriteKind } from "../../store-process/relay.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { CheckKey, TestFileRef } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import { isCodeStoreOpenFailure, type OpenCodeStoreOptions, openCodeStore } from "../store/open.js";
import type { CodeStore, CodeStoreOpenFailure } from "../store/types.js";
import { type DropCause, Drops } from "./drops.js";
import {
  type Mapper,
  type MapperOptions,
  type MapWorker,
  mapWorkerScript,
  threadMapper,
  workerMapper,
} from "./mapper.js";
import { Pace } from "./pace.js";
import type { SharedRecord } from "./parts.js";
import { type BlobCache, COVERAGE_RECORD_VERSION } from "./record.js";
import { RecordedRuns, removePayload } from "./recorded.js";
import type { CoverageRun, CoveredFile, ResultAtKeyOf, ResultKeyOf } from "./types.js";

/**
 * How long a mapped record waits for its result to be stored: the scheduler
 * stores a run's results after its report, its checks and a rerun if any.
 * A result never stored under this run (withheld, a crash) drops its record.
 */
export const RESULT_WAITS_MS = [0, 250, 1_000, 5_000, 30_000] as const;

/**
 * Row 015-79: how long, by the clock, a mapped record retries a code store
 * whose write lock another connection keeps, apart from its result waits.
 */
export const BUSY_BUDGET_MS = 120_000;

/**
 * Row 015-132 (spec 015 D8, the human 2026-12-04): how long, by the clock,
 * the daemon's writer keeps storing the records of stored results once it
 * is closed (`CoverageWriter.close`).
 */
export const SHUTDOWN_DRAIN_MS = 10_000;

/** Spec 024 D3 (row 024-03): the most records one code store write holds. */
export const MAX_BATCH_FILES = 25;

/** Row 024-03: how long a record waits for others to share its write. */
export const BATCH_WINDOW_MS = 200;

export interface CoverageWriterOptions {
  readonly commonDir: AbsolutePath;
  /** Spec 021 D22 (row 021-36): the code store's connection, through the store process. */
  readonly codeStore?: Pick<OpenCodeStoreOptions, "connection">;
  readonly format: ObjectFormat;
  /** The policy now; the code store opens only while `complexity.enabled` holds (D4). */
  readonly policy: () => Policy;
  readonly resultKey: ResultKeyOf;
  /**
   * Row 015-130: what the store holds at the key the scheduler told a run's
   * file was stored under (`runRecorded`); absent, that key is taken as is.
   */
  readonly resultAtKey?: ResultAtKeyOf;
  /** A path no record holds: Squeal's own provider, loaded by the workers. */
  readonly skip?: (path: AbsolutePath) => boolean;
  readonly now?: () => EpochMs;
  readonly log: (text: string) => void;
  readonly waitsMs?: readonly number[];
  /** How long a record retries a busy code store, by the clock; absent, `BUSY_BUDGET_MS`. */
  readonly busyMs?: number;
  /** Persists a note status lists (row 015-79): the drops by cause, bounded (`Drops`). */
  readonly note?: (text: string, topic: string) => void;
  /**
   * After each write of records is stored (row 015-12; once per batch since
   * row 024-03): the code pass judges CRAP again. A throw is logged, never
   * the writer's.
   */
  readonly onStored?: () => void;
  /**
   * The worker thread that maps payloads (row 015-42): absent, the script
   * beside the running code (`mapWorkerScript`); `null`, or none found, and
   * each payload is mapped on the main thread, paced.
   */
  readonly worker?: MapWorker | null;
  /** The main thread's share, shared with the coverage step (row 015-45); absent, its own. */
  readonly pace?: Pace;
}

/** Spec 015 D8: maps each payload and stores its record at its result's key. */
export interface CoverageWriter {
  /** A run's payloads; mapped one test file at a time, never awaited by the run. */
  collected(run: CoverageRun): void;
  /**
   * Spec 026 D9 (row 026-13): the record of `testFile` in run `runId`,
   * mapped already (on a remote host): it waits for its result, its batch
   * and the store as a mapped payload's does.
   */
  recordMapped(runId: string, testFile: TestFileRef, record: SharedRecord): void;
  /**
   * Row 015-130: the scheduler committed run `runId`'s record, each test
   * file's results stored under its key, by `testFileId`, or under none
   * (`null`). A file stored under none gets no record and counts no drop:
   * its payload is deleted, queued, waiting, mapping or still to come. One
   * stored under a key stops waiting and is stored there, while the result
   * there is still that run's (`resultAtKey`). A file not named, or a run
   * never told, waits for `resultKey` as before.
   */
  runRecorded(runId: string, storedKeys: ReadonlyMap<string, CheckKey | null>): void;
  /** Resolves once nothing is mapped or waits. */
  idle(): Promise<void>;
  /** A payload is queued or mapped, or a record waits for its result, its batch or the store (row 015-12). */
  busy(): boolean;
  /** The completed test files that got no record so far, by cause (row 015-79). */
  dropped(): Readonly<Partial<Record<DropCause, number>>>;
  /**
   * Stops waiting, stores the records batched, deletes the payloads not
   * mapped yet and closes the code store. Row 015-132: with `drainMs`, the
   * daemon's `SHUTDOWN_DRAIN_MS`, it first keeps mapping and storing,
   * unpaced, the records of results already stored, for up to `drainMs` by
   * the clock: a record waiting for its result is looked up once more and
   * waits no longer, since no result comes after the loop closed. The rest
   * counts `closed`. Absent or 0, nothing waits (as before row 015-132).
   */
  close(options?: CloseOptions): Promise<void>;
}

/** Row 015-132: how `CoverageWriter.close` ends. */
export interface CloseOptions {
  /** How long, by the writer's clock, it keeps storing records first; absent, 0. */
  readonly drainMs?: number;
}

interface Job {
  readonly runId: string;
  readonly testFile: TestFileRef;
  /** The payload to map; absent for a record mapped already (`recordMapped`). */
  readonly file?: CoveredFile;
  record?: SharedRecord;
  /**
   * Its result's key once found: a retry on a busy store stores there. A
   * run the scheduler told has it checked again at each place and write
   * (review 0.1.750 B1).
   */
  key?: CheckKey | undefined;
  /**
   * Review 0.1.750 B2: why each child file of its map was dropped, told
   * once it is stored or dropped, and never when its run stored no result.
   * Shared by its copies (`Ready`).
   */
  childDrops?: string[];
  /** The result waits it took. */
  attempt: number;
  /** When it first waited for a busy code store. */
  busySince?: EpochMs;
}

/** A job with its record and key, waiting for its batch's write (row 024-03). */
type Ready = Job & { readonly record: SharedRecord; readonly key: CheckKey };

/**
 * Off the scheduler's path (D8): `collected` only queues. Each job is
 * mapped in the worker thread while one runs, then looks for its key at
 * each of `RESULT_WAITS_MS`. A job's main-thread time, its whole map
 * without a worker, is given back before the next starts (row 015-42). The
 * worker stops when the queue is empty; a failed one is told once, and the
 * rest is mapped here. The code store is opened at the first record and
 * kept. A write that meets a busy store waits at most `BUSY_SLICE_MS`; its
 * job keeps record and key and is retried after `busyBackoffMs`, paced, and
 * the jobs after it wait with it, so retries never stack (row 015-79).
 * Spec 024 D3 (row 024-03): a record with its key waits in `ready` until
 * `MAX_BATCH_FILES` do or `BATCH_WINDOW_MS` passed, and the batch is
 * written at once, paced; `onStored` is told once per batch.
 */
export function createCoverageWriter(options: CoverageWriterOptions): CoverageWriter {
  const now = options.now ?? Date.now;
  const waits = options.waitsMs ?? RESULT_WAITS_MS;
  const busyMs = options.busyMs ?? BUSY_BUDGET_MS;
  const blobs: BlobCache = new Map();
  const queue: Job[] = [];
  /** Jobs waiting for their result, by their timer. */
  const held = new Map<NodeJS.Timeout, Job>();
  /** Jobs whose record waits for a busy code store, the first to retry first. */
  const stalled: Job[] = [];
  let retry: NodeJS.Timeout | null = null;
  let retries = 0;
  /** Records with their keys, for the next write. */
  const ready: Ready[] = [];
  /** Ends the batch window; `due` once it ended. */
  let window: NodeJS.Timeout | null = null;
  let due = false;
  const drops = new Drops(options.note);
  /** Row 015-130: the keys of the recent runs the scheduler recorded. */
  const recorded = new RecordedRuns();
  /** The run stored no result of the job's test file (row 015-130). */
  const unstored = (job: Job) => recorded.storedKey(job.runId, job.testFile) === null;
  /** The scheduler told where the job's run stored its result, or that it stored none. */
  const told = (job: Job) => recorded.storedKey(job.runId, job.testFile) !== undefined;
  let store: CodeStore | null = null;
  let running: Promise<void> | null = null;
  /**
   * Row 015-132: `close` was called (`stopping`); it drains until `drainEnds`
   * by the clock (`draining`); then nothing more is stored (`closed`).
   */
  let stopping = false;
  let draining = false;
  let drainEnds = 0;
  let closed = false;
  let closing: Promise<void> | null = null;
  /** Review 0.1.753 B1: aborted as a drain or the close starts, so a pace wait in progress ends. */
  const stopWaiting = new AbortController();
  let settle: (() => void) | null = null;
  let settled: Promise<void> | null = null;
  const pace = options.pace ?? new Pace(now);
  const script = mapWorkerScript();
  /** The worker that maps while one runs; `null` with none, or once one failed. */
  let worker: MapWorker | null =
    options.worker === undefined ? (script === null ? null : { script }) : options.worker;
  let mapper: Mapper | null = null;
  /** The job whose payload is mapped now (review 0.1.750 B2). */
  let mappingJob: Job | null = null;
  const childDropped = (path: string, why: string): void => {
    options.log(`coverage: ${path}: a child process's file was dropped: ${why}`);
    drops.count("child", path, why, stopping);
  };
  /** Tells the job's child drops kept so far, once each. */
  const tellChildren = (job: Job): void => {
    for (const why of job.childDrops?.splice(0) ?? []) childDropped(job.testFile.path, why);
  };
  /**
   * Row 015-130: a job whose run stored no result, or whose result a newer
   * run's replaced: its payload and its child drops go, with no drop.
   */
  const discard = (job: Job): void => {
    job.childDrops?.splice(0);
    removePayload(job.file);
  };
  const mapping: MapperOptions = {
    format: options.format,
    skip: options.skip ?? (() => false),
    pace,
    // Spec 020 D12: a child's file dropped alone; its test file keeps its record. Review
    // 0.1.750 B2: the job being mapped keeps it until the job is stored or dropped.
    childDropped: (testFile, why) => {
      const job = mappingJob;
      if (job?.childDrops !== undefined && testFileId(job.testFile) === testFileId(testFile)) {
        job.childDrops.push(why);
      } else childDropped(testFile.path, why);
    },
  };
  const mapperNow = (): Mapper => {
    if (mapper !== null) return mapper;
    const thread = worker;
    if (thread === null) return threadMapper(mapping, blobs);
    try {
      mapper = workerMapper(thread, mapping, (error) => failed(thread, error));
    } catch (error) {
      failed(thread, error);
      return threadMapper(mapping, blobs);
    }
    return mapper;
  };
  const mapOf = async (file: CoveredFile): Promise<SharedRecord> => {
    try {
      return await mapperNow().map(file);
    } catch (error) {
      // A job the worker did not answer for keeps its payload, for this thread (review 0.1.305 B2).
      if (closed || !existsSync(file.payload)) throw error;
      return threadMapper(mapping, blobs).map(file);
    }
  };
  const failed = (thread: MapWorker, error: unknown) => {
    if (worker !== thread) return;
    worker = null;
    mapper = null;
    options.log(
      `coverage: the mapping worker failed (${String(error)}); mapping on the main thread`,
    );
  };

  /** A completed test file that got no record: counted by cause, `why` logged; close notes the rest. */
  const drop = (job: Job, cause: DropCause, why?: string): void => {
    tellChildren(job);
    removePayload(job.file);
    if (why !== undefined) options.log(`coverage: ${job.testFile.path}: ${why}`);
    drops.count(cause, job.testFile.path, why, stopping);
  };

  const open = (): CodeStore | CodeStoreOpenFailure => {
    if (store !== null) return store;
    const opened = openCodeStore(options.commonDir, options.policy(), options.codeStore);
    if (!isCodeStoreOpenFailure(opened)) store = opened;
    return opened;
  };
  /**
   * The batch's records at their keys, how many were stored; a busy store keeps
   * each record and key for a retry, never mapping it again. Another error
   * writes each record of a batch alone, so one record's error drops one.
   */
  const write = async (all: readonly Ready[]): Promise<number> => {
    const batch = stillOurs(all);
    if (batch.length === 0) return 0;
    let cause: DropCause = "store-open";
    try {
      const opened = open();
      if (isCodeStoreOpenFailure(opened)) {
        const why = `the code store did not open: ${JSON.stringify(opened)}`;
        for (const job of batch) drop(job, cause, why);
        return 0;
      }
      cause = "store-error";
      const items = batch.map(({ key, record }) => ({
        key: { resultKey: key, providerVersion: COVERAGE_RECORD_VERSION },
        record,
        at: now(),
      }));
      // Row 021-36: a record's parts may run twice, so the store process may write them in slices;
      // `putPartsBatch` ends once they are written, so `onStored`'s step reads them.
      await withWriteKind(
        "record",
        () => withBusySlice(BUSY_SLICE_MS, () => opened.coverage.putPartsBatch(items)),
        true,
      );
      for (const job of batch) tellChildren(job);
      return batch.length;
    } catch (error) {
      if (isBusy(error)) for (const job of batch) stall(job);
      else if (batch.length > 1) return alone(batch);
      else for (const job of batch) drop(job, cause, String(error));
      return 0;
    }
  };
  /**
   * Review 0.1.750 B1: each record of a run the scheduler told is checked
   * again as its write starts, so one a newer run's replaced never
   * overwrites that run's: discarded with no drop, and one whose result went
   * waits for it again. A run never told keeps the key it found.
   */
  const stillOurs = (batch: readonly Ready[]): Ready[] => {
    const kept: Ready[] = [];
    for (const job of batch) {
      let key: CheckKey | null | undefined;
      try {
        key = told(job) ? keyOf(job) : job.key;
      } catch (error) {
        drop(job, "no-result", String(error));
        continue;
      }
      if (key === null) discard(job);
      else if (key !== undefined) kept.push({ ...job, key });
      else if (closed) drop(job, "no-result", `no result of run ${job.runId}`);
      else later({ ...job, key: undefined });
    }
    return kept;
  };
  const alone = async (batch: readonly Ready[]): Promise<number> => {
    let stored = 0;
    for (const job of batch) {
      if (stalled.length > 0) stall(job);
      else stored += await write([job]);
    }
    return stored;
  };
  /** Writes the next batch of `ready`, then tells `onStored` once. */
  const flush = async (): Promise<void> => {
    const batch = ready.splice(0, MAX_BATCH_FILES);
    if (ready.length === 0) endWindow();
    if (batch.length === 0) return;
    const stored = await pace.measure(() => write(batch));
    if (stored === 0) return;
    retries = 0;
    try {
      options.onStored?.();
    } catch (error) {
      const more = stored > 1 ? ` and ${stored - 1} more` : "";
      options.log(`coverage: after storing ${batch[0]?.testFile.path}${more}: ${String(error)}`);
    }
  };
  const endWindow = (): void => {
    if (window !== null) clearTimeout(window);
    window = null;
    due = false;
  };
  /** Keeps a record with its key for the next batch; the first of a batch opens its window. */
  const batched = (job: Ready): void => {
    ready.push(job);
    // Row 015-132: a drain writes at once, with no window.
    if (draining) due = true;
    if (window !== null || due) return;
    window = setTimeout(() => {
      window = null;
      due = true;
      start();
    }, BATCH_WINDOW_MS);
    window.unref();
  };
  /** Waits for the busy store's next retry, unless its budget is spent. */
  const stall = (job: Job): void => {
    job.busySince ??= now();
    const waited = now() - job.busySince;
    if (waited >= busyMs) {
      drop(job, "busy", `the code store stayed locked for ${Math.round(waited / 1000)} s`);
      return;
    }
    stalled.push(job);
    if (retry !== null) return;
    retry = setTimeout(() => {
      retry = null;
      queue.unshift(...stalled.splice(0));
      start();
    }, busyBackoffMs(retries++));
    retry.unref();
  };
  const later = (job: Job): void => {
    // Row 015-132: no result comes once the writer drains, so none is waited for.
    const wait = draining ? undefined : waits[job.attempt];
    if (wait === undefined) {
      options.log(`coverage: no result of run ${job.runId} for ${job.testFile.path}`);
      drop(job, "no-result");
      return;
    }
    const timer = setTimeout(() => {
      held.delete(timer);
      queue.push(job);
      start();
    }, wait);
    timer.unref();
    held.set(timer, job);
  };
  /**
   * The job's result's key: the one the scheduler told (row 015-130) while
   * its result is still there, else as `resultKey` finds it; `null`, the job
   * is discarded: no result of it was stored, or a newer run's replaced it.
   */
  const keyOf = (job: Job): CheckKey | null | undefined => {
    const told = recorded.storedKey(job.runId, job.testFile);
    if (told === undefined) return options.resultKey(job.runId, job.testFile);
    if (told === null) return null;
    const at = options.resultAtKey?.(job.runId, job.testFile, told) ?? "ours";
    if (at === "ours") return told;
    return at === "replaced" ? null : undefined;
  };
  /** One paced unit: the job's key, kept once found, then its record batched, unless the store is busy. */
  const place = (job: Job, record: SharedRecord): void => {
    // Review 0.1.750 B1: a told run's key is checked again, a busy store's retry's too.
    if (job.key === undefined || told(job)) {
      if (job.key === undefined) job.attempt++;
      const key = keyOf(job);
      if (key === null) {
        discard(job);
        return;
      }
      job.key = key;
    }
    if (job.key === undefined) later(job);
    // While a record waits for the store, the next waits with it: one retry, one slice.
    else if (stalled.length > 0) stall(job);
    else batched({ ...job, record, key: job.key });
  };
  /** The job's record: mapped already (on a remote host, or before a wait), or mapped now. */
  const mapJob = async (job: Job): Promise<SharedRecord> => {
    if (job.record !== undefined) return job.record;
    job.childDrops ??= [];
    mappingJob = job;
    try {
      // A record mapped already has no payload: only one with a payload is mapped here.
      job.record = await mapOf(job.file as CoveredFile);
      return job.record;
    } finally {
      mappingJob = null;
    }
  };
  const step = async (job: Job): Promise<void> => {
    // Row 015-130: a job whose run stored no result is not mapped.
    if (unstored(job)) return discard(job);
    let record: SharedRecord;
    try {
      record = await mapJob(job);
    } catch (error) {
      if (unstored(job)) return discard(job);
      drop(job, closed ? "closed" : "map-error", closed ? undefined : String(error));
      return;
    }
    if (unstored(job)) return discard(job);
    if (closed) {
      drop(job, "closed");
      return;
    }
    try {
      pace.measure(() => place(job, record));
    } catch (error) {
      // Only the result's lookup throws here: `write` takes its own.
      drop(job, "no-result", String(error));
    }
  };
  /** A batch is full, or its window ended. */
  const flushing = () => ready.length >= MAX_BATCH_FILES || (due && ready.length > 0);
  const quiet = () =>
    running === null && held.size === 0 && stalled.length === 0 && ready.length === 0;
  /** Waits until the main thread's next unit may start, unless the writer drains or closed. */
  const paced = async (): Promise<void> => {
    while (!draining && !closed) {
      await pace.wait(stopWaiting.signal);
      if (pace.due()) return;
    }
  };
  /** Row 015-132: the drain's time is up by the clock; its timer may not have fired yet. */
  const drained = () => draining && now() >= drainEnds;
  const loop = async () => {
    for (;;) {
      while (!closed && flushing()) {
        await paced();
        if (!closed) await flush();
      }
      // Past the drain's end, `close` drops what is still queued.
      if (closed || drained()) break;
      const job = queue.shift();
      if (job === undefined) break;
      // One test file at a time, once the one before, or a coverage step, had its time back.
      await paced();
      if (closed) {
        drop(job, "closed");
        break;
      }
      await step(job);
    }
    running = null;
    // The worker stops with the queue, so it holds no memory between runs.
    void mapper?.close();
    mapper = null;
    if (quiet()) settle?.();
  };
  const start = () => {
    running ??= loop();
  };
  /**
   * Row 015-130: the run's jobs the scheduler stored no result of are
   * deleted from the queue and the waits; those it stored wake at once.
   */
  const recordedRun = (runId: string): void => {
    for (let i = queue.length - 1; i >= 0; i--) {
      const job = queue[i] as Job;
      if (job.runId === runId && unstored(job)) discard(queue.splice(i, 1)[0] as Job);
    }
    for (const [timer, job] of held) {
      if (job.runId !== runId || recorded.storedKey(runId, job.testFile) === undefined) continue;
      clearTimeout(timer);
      held.delete(timer);
      if (unstored(job)) discard(job);
      else queue.push(job);
    }
    if (queue.length > 0) start();
    else if (quiet()) settle?.();
  };

  /** Resolves once nothing is mapped or waits. */
  const idle = (): Promise<void> => {
    if (quiet()) return Promise.resolve();
    settled ??= new Promise<void>((resolve) => {
      settle = () => {
        settle = null;
        settled = null;
        resolve();
      };
    });
    return settled;
  };
  /**
   * Row 015-132: the jobs whose results are stored keep being mapped and
   * stored, unpaced, until none is left or `drainMs` passed by the clock.
   * Waiting jobs are looked up once more at once; a busy store is retried
   * within the bound. Then `finish` drops the rest as `closed`.
   */
  const drain = async (drainMs: number): Promise<void> => {
    draining = true;
    stopWaiting.abort();
    drainEnds = now() + drainMs;
    for (const [timer, job] of held) {
      clearTimeout(timer);
      queue.push(job);
    }
    held.clear();
    endWindow();
    due = true;
    // With nothing to do the loop would end before `start` keeps it: `running` would stay set.
    if (queue.length > 0 || ready.length > 0) start();
    let timer: NodeJS.Timeout | undefined;
    const bound = new Promise<void>((resolve) => {
      timer = setTimeout(resolve, drainMs);
    });
    await Promise.race([idle(), bound]);
    clearTimeout(timer);
    const left = queue.length + stalled.length + (running === null ? 0 : 1);
    if (left > 0) {
      options.log(
        `coverage: the shutdown drain ended after ${drainMs} ms with ${left} test files left`,
      );
    }
    draining = false;
  };

  const shut = async (drainMs: number): Promise<void> => {
    stopping = true;
    if (drainMs > 0) await drain(drainMs);
    await finish();
  };

  const finish = async (): Promise<void> => {
    closed = true;
    stopWaiting.abort();
    for (const [timer, job] of held) {
      clearTimeout(timer);
      drop(job, "closed");
    }
    held.clear();
    if (retry !== null) clearTimeout(retry);
    retry = null;
    for (const job of stalled.splice(0)) drop(job, "closed");
    await mapper?.close();
    await running;
    // Row 024-03: the records mapped with their keys are stored, not dropped.
    endWindow();
    while (ready.length > 0) await flush();
    if (retry !== null) clearTimeout(retry);
    retry = null;
    for (const job of stalled.splice(0)) drop(job, "closed");
    for (const job of queue.splice(0)) drop(job, "closed");
    store?.close();
    store = null;
    drops.tell();
    settle?.();
  };

  return {
    collected(run) {
      for (const file of run.files) {
        const job = { runId: run.runId, testFile: file.testFile, file, attempt: 0 };
        if (stopping) drop(job, "closed");
        else if (unstored(job)) removePayload(file);
        else queue.push(job);
      }
      if (queue.length > 0) start();
    },
    recordMapped(runId, testFile, record) {
      const job: Job = { runId, testFile, record, attempt: 0 };
      if (stopping) return drop(job, "closed");
      if (unstored(job)) return;
      queue.push(job);
      start();
    },
    runRecorded(runId, storedKeys) {
      recorded.record(runId, storedKeys);
      if (!closed) recordedRun(runId);
    },
    busy: () => !quiet() || queue.length > 0,
    dropped: () => drops.counts(),
    idle,
    close(options = {}) {
      closing ??= shut(options.drainMs ?? 0);
      return closing;
    },
  };
}
