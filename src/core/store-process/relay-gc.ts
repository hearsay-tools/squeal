import { setFlagsFromString } from "node:v8";
import { runInNewContext } from "node:vm";
import { type GcFunction, readHeapInUse, readMemory } from "../daemon/idle-gc.js";

/*
 * Spec 025 D17 (row 025-54): the code-store relay thread's last-resort GC
 * at the daemon's idle GC. The thread has its own V8 heap, which the main
 * thread's GC never reaches: after a start's complexity batches it held
 * 151.5 MiB in use, and one last-resort GC in it took the daemon from 349.9
 * to 169.4 MiB PSS (research `idle-daemon-ram.md` 1).
 *
 * `gc` reaches a context only while V8's `--expose-gc` flag is on, and the
 * flag is the whole process's: a context made by any thread meanwhile gets
 * `gc` too. Row 011-69 keeps it from Vitest's threads in the daemon's
 * process by turning the flag on only at the idle GC, when no tier runs,
 * and off again before the main thread goes on. A Worker takes no
 * `--expose-gc` in its `execArgv` (`ERR_WORKER_INVALID_EXEC_ARGV`), and the
 * relay thread starts while the start's tiers may run. So the main thread
 * lends it at an idle GC (`lendGc`): it turns the flag on, posts the
 * thread a signal, and blocks until the thread made its context
 * (`ThreadGc.answer`), then turns the flag off. While it blocks, no tier
 * can start: they start from its event loop. The thread keeps the `gc` it
 * took for its life.
 */

/** The lend's states, one `Int32` shared by the two threads. */
const POSTED = 0;
const LOOKING = 1;
const FOUND = 2;
const NONE = 3;
const MISSED = 4;

/**
 * How the lend went: the thread took `gc`; it found none with the flag on;
 * it did not answer in time, so the flag went off unused.
 */
export type LendOutcome = "found" | "none" | "missed";

/**
 * The main thread's side: `--expose-gc` on, `post` the thread its signal,
 * wait up to `waitMs` for it to look, flag off. A thread busy in a
 * synchronous write past `waitMs` is missed, and tried at the next idle GC.
 */
export function lendGc(post: (signal: Int32Array) => void, waitMs: number): LendOutcome {
  const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
  // Started with `--expose-gc`: the flag is on for good, and every context has `gc`.
  const own = typeof (globalThis as { gc?: unknown }).gc === "function";
  if (!own) setFlagsFromString("--expose-gc");
  try {
    post(signal);
    Atomics.wait(signal, 0, POSTED, waitMs);
    // Not looking yet: it will not look under this signal.
    if (Atomics.compareExchange(signal, 0, POSTED, MISSED) === POSTED) return "missed";
    // Looking: a context's creation, a few milliseconds.
    Atomics.wait(signal, 0, LOOKING, waitMs);
    const state = Atomics.load(signal, 0);
    return state === FOUND ? "found" : state === NONE ? "none" : "missed";
  } finally {
    if (!own) setFlagsFromString("--no-expose-gc");
  }
}

const LAST_RESORT = { type: "major", execution: "sync", flavor: "last-resort" } as const;

/** The relay thread's side: the `gc` it took, and its last-resort GC. */
export class ThreadGc {
  #gc: GcFunction | null = null;

  /** Answers the main thread's lend: looks for `gc` while it holds the flag on. */
  answer(signal: Int32Array): void {
    if (Atomics.compareExchange(signal, 0, POSTED, LOOKING) !== POSTED) return;
    try {
      this.#gc ??= lookHere();
    } catch {
      // No context: no `gc`, and the main thread is told so.
    }
    Atomics.store(signal, 0, this.#gc === null ? NONE : FOUND);
    Atomics.notify(signal, 0);
  }

  /**
   * One last-resort GC of this thread's heap; the line for the daemon's
   * log, as the main thread's idle GC writes one. `null` without `gc`.
   */
  collect(): string | null {
    const gc = this.#gc;
    if (gc === null) return null;
    const heapBefore = readHeapInUse();
    const before = readMemory();
    const start = performance.now();
    try {
      gc(LAST_RESORT);
    } catch (error) {
      this.#gc = null;
      return `the code-store relay thread's last-resort GC failed (${String(error)}); it runs on without it`;
    }
    const pause = Math.round(performance.now() - start);
    const heapAfter = readHeapInUse();
    const after = readMemory();
    const what = before.kind === "private" ? "private memory" : "RSS";
    return (
      `the code-store relay thread's last-resort GC took its heap in use from ` +
      `${mib(heapBefore)} to ${mib(heapAfter)} MiB, and the daemon's ${what} from ` +
      `${mib(before.bytes)} to ${mib(after.bytes)} MiB, in a ${pause} ms pause`
    );
  }
}

/** This thread's `gc`: its own when Node was started with `--expose-gc`, else a fresh context's. */
function lookHere(): GcFunction | null {
  const own: unknown = (globalThis as { gc?: unknown }).gc;
  if (typeof own === "function") return own as GcFunction;
  const gc: unknown = runInNewContext("typeof gc === 'function' ? gc : null");
  return typeof gc === "function" ? (gc as GcFunction) : null;
}

const mib = (bytes: number) => Math.round(bytes / 2 ** 20);
