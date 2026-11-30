/*
 * Row 011-447 (#337): a `squeal status` call that took longer than
 * `SLOW_CALL_MS` records where its time went, so the next slow or killed
 * call can be told apart: a slow process start, a busy store, the wait for
 * the daemon's sync, or the text. The CLI begins the timing (`beginCallTiming`),
 * the store reads note their phases (`withStatusStore`), and the CLI ends it
 * and writes the record (`src/cli/status-timing.ts`). Nothing is noted while
 * no call is timed, so the daemon's own reads note nothing.
 */

/** A status call slower than this writes its timing record. */
export const SLOW_CALL_MS = 5_000;

/** Where a status call's time went, in ms; each phase rounded. */
export interface CallTiming {
  /** Process start to the first store open: Node's start, module load, argument parsing. */
  readonly start: number;
  /** Opening the store, summed over the reads. */
  readonly storeOpen: number;
  /** Waiting on a busy store: the attempts SQLite answered busy and the pauses between them. */
  readonly busyRetries: number;
  /** How many attempts the store answered busy. */
  readonly busyAttempts: number;
  /** Between two reads: the wait for the daemon's sync, its settle time and the poll pauses. */
  readonly syncSettle: number;
  /** Inside the read transactions. */
  readonly reads: number;
  /** How many reads opened the store. */
  readonly readCount: number;
  /** After the last read: building and printing the answer. */
  readonly render: number;
  /** Process start to the call's end. */
  readonly total: number;
}

interface Running {
  readonly clock: () => number;
  first: number | null;
  lastEnd: number | null;
  storeOpen: number;
  busyRetries: number;
  busyAttempts: number;
  syncSettle: number;
  reads: number;
  readCount: number;
}

let running: Running | null = null;

/** Starts timing this process's status call; `clock` is ms since the process started. */
export function beginCallTiming(clock: () => number = () => performance.now()): void {
  running = {
    clock,
    first: null,
    lastEnd: null,
    storeOpen: 0,
    busyRetries: 0,
    busyAttempts: 0,
    syncSettle: 0,
    reads: 0,
    readCount: 0,
  };
}

/** The timed call's clock, or `null` while no call is timed: the reads then note nothing. */
export function callClock(): number | null {
  return running === null ? null : running.clock();
}

/** A store read began at `at` (`callClock`): the time since the last read ended was the sync's. */
export function noteReadStart(at: number | null): void {
  if (running === null || at === null) return;
  running.first ??= at;
  if (running.lastEnd !== null) running.syncSettle += Math.max(0, at - running.lastEnd);
}

/** A phase of one store read took `ms`. */
export function notePhase(phase: "storeOpen" | "busyRetries" | "reads", ms: number): void {
  if (running === null) return;
  running[phase] += Math.max(0, ms);
  if (phase === "busyRetries") running.busyAttempts++;
  if (phase === "reads") running.readCount++;
}

/** A store read ended. */
export function noteReadEnd(): void {
  if (running !== null) running.lastEnd = running.clock();
}

/** Ends the timing: the call's phases, or `null` when no call was timed. */
export function endCallTiming(): CallTiming | null {
  const r = running;
  running = null;
  if (r === null) return null;
  const total = r.clock();
  const start = r.first ?? total;
  return {
    start: Math.round(start),
    storeOpen: Math.round(r.storeOpen),
    busyRetries: Math.round(r.busyRetries),
    busyAttempts: r.busyAttempts,
    syncSettle: Math.round(r.syncSettle),
    reads: Math.round(r.reads),
    readCount: r.readCount,
    render: Math.round(total - (r.lastEnd ?? start)),
    total: Math.round(total),
  };
}

/** `start 4210 ms, store open 12 ms, busy retries 0 ms (0), sync settle 2100 ms, reads 30 ms (3), render 8 ms`. */
export function callTimingText(t: CallTiming): string {
  return (
    `start ${t.start} ms, store open ${t.storeOpen} ms, ` +
    `busy retries ${t.busyRetries} ms (${t.busyAttempts}), sync settle ${t.syncSettle} ms, ` +
    `reads ${t.reads} ms (${t.readCount}), render ${t.render} ms`
  );
}
