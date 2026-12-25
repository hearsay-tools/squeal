/*
 * Spec 021 D3 (row 021-09): a daemon that holds the code store's write lock,
 * for `hold-code-wait.test.ts`: for `hold` ms, or with `told` until its stdin
 * ends. While it holds it, it tries the main store's write lock every 10 ms
 * and measures how long that store stayed taken.
 *
 *   code-holder <code.sqlite> <store.sqlite> <hold ms | told> [init]
 *
 * With `init` it makes the code store first, a new WAL file at schema 0,
 * and holds the lock as a daemon that initializes it does, an uncommitted
 * table written (review 0.1.434, B5). Prints `held` once the code lock is
 * taken, then `{"free":n,"longestMs":n}` before it commits, and exits 0:
 * the tries that found the main store free, and the longest time between
 * two of them, the end counted as one.
 */
import { DatabaseSync } from "node:sqlite";

const [code, store, hold, mode] = process.argv.slice(2);
if (code === undefined || store === undefined || hold === undefined) {
  throw new Error("usage: code-holder <code.sqlite> <store.sqlite> <hold ms | told> [init]");
}
const held = new DatabaseSync(code);
if (mode === "init") held.exec("PRAGMA journal_mode = WAL");
held.exec("BEGIN IMMEDIATE");
if (mode === "init") held.exec("CREATE TABLE initializing (x)");
const main = new DatabaseSync(store);
main.exec("PRAGMA busy_timeout = 0");
console.log("held");
let ended = false;
if (hold === "told") {
  process.stdin.on("end", () => {
    ended = true;
  });
  process.stdin.resume();
} else {
  setTimeout(() => {
    ended = true;
  }, Number(hold));
}
let free = 0;
let longestMs = 0;
let last = performance.now();
const tick = () => {
  const now = performance.now();
  if (ended) {
    console.log(JSON.stringify({ free, longestMs: Math.max(longestMs, now - last) }));
    held.exec("COMMIT");
    held.close();
    main.close();
    return;
  }
  try {
    main.exec("BEGIN IMMEDIATE");
    main.exec("ROLLBACK");
    free++;
    longestMs = Math.max(longestMs, now - last);
    last = now;
  } catch {
    // taken: the time since the last free try goes on
  }
  setTimeout(tick, 10);
};
tick();
