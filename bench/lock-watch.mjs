// The kernel's view of the stores' write locks, the same for both backends and still there
// when a daemon cannot report its own. SQLite's WAL writer holds an exclusive lock on byte
// 120 of the `-shm` file, which /proc/locks names. Reads only; takes no lock itself.
// A sample every 20 ms: one process's holds with a shorter gap between them read as one, so
// this is an upper bound beside a backend's own telemetry. Runs in a worker, so the
// harness's own synchronous reads do not hide a hold.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";
import { sleep } from "./lib.mjs";

const WRITER = 120;
export const EVERY_MS = 20;

/** `<inode>:<pid>` of every exclusive lock on a WAL writer byte in the text of /proc/locks. */
export function writersOf(text) {
  const out = new Set();
  for (const line of text.split("\n")) {
    // `7: POSIX  ADVISORY  WRITE 4242 fd:01:131075 120 120`; a waiter's line has `->`.
    const m =
      /^\d+: (?:POSIX|OFDLCK)\s+ADVISORY\s+WRITE (-?\d+) \w+:\w+:(\d+) (\d+) (\d+|EOF)$/.exec(line);
    if (!m) continue;
    const end = m[4] === "EOF" ? Number.POSITIVE_INFINITY : Number(m[4]);
    if (Number(m[3]) <= WRITER && end >= WRITER) out.add(`${m[2]}:${m[1]}`);
  }
  return out;
}

/** Folds samples into holds. `sample(at, writers)`, then `holds()`: longest first. */
export function holdTracker() {
  const open = new Map();
  const done = [];
  return {
    sample(at, writers) {
      for (const [id, hold] of open) {
        if (writers.has(id)) hold.last = at;
        else {
          done.push(hold);
          open.delete(id);
        }
      }
      for (const [id, store] of writers)
        if (!open.has(id)) open.set(id, { store, first: at, last: at });
    },
    holds: () =>
      [...done, ...open.values()]
        .map((h) => ({ store: h.store, at: h.first, ms: h.last - h.first }))
        .sort((a, b) => b.ms - a.ms),
  };
}

/** What a report needs of a list of holds: the longest, how many passed 250 ms, and each of those (at least ten). */
export function summarizeHolds(holds) {
  const over250ms = holds.filter((h) => h.ms > 250).length;
  return {
    maxMs: holds[0]?.ms ?? 0,
    over250ms,
    longest: holds.slice(0, Math.max(10, over250ms)),
  };
}

/** Watches the stores in `dir` until `stop()`, which resolves to `summarizeHolds`. */
export function watchLocks(dir) {
  const worker = new Worker(new URL(import.meta.url), { workerData: { dir } });
  const result = new Promise((resolve, reject) => {
    worker.once("message", resolve);
    worker.once("error", reject);
  });
  // A watcher that failed is reported by stop(), not as an unhandled rejection before it.
  result.catch(() => {});
  return {
    stop() {
      worker.postMessage("stop");
      return result;
    },
  };
}

async function watch({ dir }) {
  const tracker = holdTracker();
  let running = true;
  parentPort.once("message", () => {
    running = false;
  });
  let samples = 0;
  while (running) {
    const inodes = new Map();
    for (const store of ["store", "code", "lint"]) {
      const shm = statSync(join(dir, `${store}.sqlite-shm`), { throwIfNoEntry: false });
      if (shm) inodes.set(String(shm.ino), store);
    }
    const writers = new Map();
    for (const id of writersOf(readFileSync("/proc/locks", "utf8"))) {
      const store = inodes.get(id.split(":")[0]);
      if (store) writers.set(id, store);
    }
    tracker.sample(Date.now(), writers);
    samples++;
    await sleep(EVERY_MS);
  }
  parentPort.postMessage({ samples, ...summarizeHolds(tracker.holds()) });
}
if (!isMainThread && workerData?.dir) await watch(workerData);
