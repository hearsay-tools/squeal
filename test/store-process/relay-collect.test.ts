import { readdirSync, readFileSync, readlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { Worker } from "node:worker_threads";
import { afterEach, describe, expect, it } from "vitest";
import { isCodeStoreOpenFailure, openCodeStore } from "../../src/core/code/store/open.js";
import type { CodeStore } from "../../src/core/code/store/types.js";
import {
  type Clone,
  clone,
  holdLock,
  ON,
  openThrough,
  relay,
  storeProcess,
  until,
  warm,
} from "./helpers.js";

/*
 * Spec 025 D17 (row 025-54, review 0.1.788 B1): at the daemon's idle
 * release the code-store relay's thread, whose V8 heap held 150 to 180 MiB
 * after a start (research `idle-daemon-ram.md` 1), is replaced by a fresh
 * one once no batch is in flight; its heap goes with it. No `gc` is taken,
 * so `--expose-gc` is never on while the project's own threads run (row
 * 011-69). The old thread hands its lease to the new one, so the store
 * process never counts the daemon gone. D19 (B2): with a batch in flight,
 * the thread's own write connection is shrunk once that batch settled;
 * the replaced thread closes it.
 */

const clones: Clone[] = [];
afterEach(async () => {
  for (const at of clones.splice(0)) await at.cleanup();
});
const fresh = () => {
  const at = clone();
  clones.push(at);
  return at;
};

/** The line `CodeRelay` logs once a new thread took the old one's place. */
const REPLACED = /relay thread was replaced at the idle release(?:; its (\d+) MiB of heap in use)?/;

/** A relay whose log lines, and the batches settled when each came, the test reads. */
function logged(at: Clone) {
  const lines: { readonly line: string; readonly settled: number }[] = [];
  const through = relay(at, "w1", {
    log: (line) => lines.push({ line, settled: through.counts.direct + through.counts.sent }),
  });
  const store = openThrough(at, through);
  const replaced = () => lines.filter(({ line }) => REPLACED.test(line));
  return { through, store, lines, replaced };
}

/** A transition of `f`'s complexity at `revision`: a row each `append` adds. */
const transition = (revision: number) => ({
  worktreeId: "w1",
  check: { kind: "code" as const, path: "src/a.ts", qualifiedName: "f", occurrence: 0 },
  measure: "complexity" as const,
  kind: "first-seen-fail" as const,
  from: null,
  to: "fail" as const,
  fromValue: null,
  toValue: 25,
  threshold: 20,
  revision,
  at: 1_000 + revision,
});

const revisions = (store: CodeStore) =>
  store.transitions.history("w1", transition(0).check).map((row) => row.revision);
const upTo = (n: number) => Array.from({ length: n }, (_, i) => i + 1);

/** A write through the relay, settled once `sent` resolves. */
async function written(store: CodeStore, key: string, value: string): Promise<void> {
  store.meta.set(key, value);
  await store.sent();
}

/** This process's open files that are the clone's `code.sqlite` itself (Linux). */
function codeStoreFds(at: Clone): number {
  const path = join(at.commonDir, "squeal", "code.sqlite");
  return readdirSync("/proc/self/fd").filter((fd) => {
    try {
      return readlinkSync(`/proc/self/fd/${fd}`) === path;
    } catch {
      return false;
    }
  }).length;
}

// Each test starts relay threads from the sources: slow on a loaded host.
describe("the relay thread is replaced at the daemon's idle release (row 025-54)", {
  timeout: 60_000,
}, () => {
  it("is replaced once the batches in flight settled; a batch after it goes to the new thread", async () => {
    const at = fresh();
    const { through, store, replaced } = logged(at);
    await written(store, "warm", "1");

    // No store process: the thread writes the batch itself, and waits for the lock.
    const holder = await holdLock(at, 800);
    store.meta.set("a", "1");
    through.collect();
    store.meta.set("b", "2");
    await store.sent();
    await holder.done;
    await until(() => replaced().length === 1, 30_000);
    store.meta.set("c", "3");
    await store.sent();

    // Warm, `a` and `b` settled before the old thread left; `c` was the new thread's.
    expect(replaced().map(({ settled }) => settled)).toEqual([3]);
    expect(through.counts).toMatchObject({ direct: 4, failed: 0 });
    expect([store.meta.get("a"), store.meta.get("b"), store.meta.get("c")]).toEqual([
      "1",
      "2",
      "3",
    ]);
  });

  it("writes the batches posted while it is replaced once each, in order, by the new thread", async () => {
    const at = fresh();
    const { through, store, replaced } = logged(at);
    await written(store, "warm", "1");

    through.collect();
    for (let revision = 1; revision <= 10; revision++)
      store.transitions.append([transition(revision)]);
    await store.sent();

    expect(replaced().map(({ settled }) => settled)).toEqual([1]);
    expect(revisions(store)).toEqual(upTo(10));
    expect(through.counts).toMatchObject({ direct: 11, failed: 0 });
  });

  it("writes each batch posted around its releases exactly once and in order", async () => {
    const at = fresh();
    const { through, store, replaced } = logged(at);
    await written(store, "warm", "1");

    for (let revision = 1; revision <= 30; revision++) {
      store.transitions.append([transition(revision)]);
      if (revision % 10 === 0) through.collect();
    }
    await store.sent();
    await until(() => replaced().length >= 1, 30_000);
    store.transitions.append([transition(31)]);
    await store.sent();

    expect(revisions(store)).toEqual(upTo(31));
    expect(through.counts).toMatchObject({ direct: 32, failed: 0 });
  });

  it("lets the thread's heap go: a replaced thread held the large batches' garbage", async () => {
    const at = fresh();
    const { through, store, replaced } = logged(at);
    // Three 32 MiB values: each crosses to the thread, is encoded and bound, then is garbage.
    for (const key of ["x", "y", "z"]) await written(store, key, key.repeat(32 * 2 ** 20));

    through.collect();
    await until(() => replaced().length === 1, 30_000);

    const heap = Number(REPLACED.exec(replaced()[0]?.line ?? "")?.[1]);
    console.log(`replaced relay thread's heap in use: ${heap} MiB`);
    expect(heap).toBeGreaterThanOrEqual(32);
    await written(store, "after", "1");
    expect(through.counts.failed).toBe(0);
  });

  it("ends each replaced thread: the process keeps as many threads as before", async () => {
    if (process.platform !== "linux") return;
    const threads = () =>
      Number(/^Threads:\s+(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))?.[1]);
    const at = fresh();
    const { through, store, replaced } = logged(at);
    await written(store, "warm", "1");
    await new Promise((resolve) => setTimeout(resolve, 500));
    const before = threads();

    for (let round = 1; round <= 3; round++) {
      through.collect();
      await until(() => replaced().length === round, 30_000);
      await written(store, "round", String(round));
    }
    await until(() => threads() <= before, 10_000);

    expect(threads()).toBeLessThanOrEqual(before);
  });

  it("closes the thread's own write connection with the old thread", async () => {
    if (process.platform !== "linux") return;
    const at = fresh();
    const lines: string[] = [];
    const through = relay(at, "w1", { log: (line) => lines.push(line) });
    // The test's own connection is closed first. SQLite keeps a closed connection's
    // file open while another in the process holds a lock on it: the thread's.
    const store = openCodeStore(at.commonDir, ON, through.codeStoreOptions());
    if (isCodeStoreOpenFailure(store)) throw new Error("open failed");
    await written(store, "warm", "1");
    store.close();
    expect(codeStoreFds(at)).toBeGreaterThan(0);

    through.collect();
    await until(() => lines.some((line) => REPLACED.test(line)), 30_000);
    await until(() => codeStoreFds(at) === 0, 30_000);

    expect(through.counts).toMatchObject({ direct: 1, failed: 0 });
  });

  it("hands its lease over: the store process keeps its client through the release, and stops when it leaves", async () => {
    const at = fresh();
    const running = await storeProcess(at, { graceMs: 1_000, checkMs: 25 });
    let ended: string | null = null;
    void running.ended.then((end) => {
      ended = end;
    });
    const lines: string[] = [];
    const through = relay(at, "w1", { log: (line) => lines.push(line) });
    const store = openThrough(at, through);
    await warm(through, store);

    through.collect();
    await until(() => lines.some((line) => REPLACED.test(line)), 30_000);
    // Past the store process's grace: a lease dropped at the handover would have ended it.
    await new Promise((resolve) => setTimeout(resolve, 2_000));
    expect(ended).toBeNull();
    await written(store, "after", "1");
    expect(through.counts).toMatchObject({ sent: 1, direct: 0, failed: 0 });

    // The new thread releases the lease it was handed: the store process stops.
    await through.close(true);
    expect(await running.ended).toBe("stopped");
  });

  it("closes a relay whose thread is being replaced, the lease released by the thread that holds it", async () => {
    const at = fresh();
    const running = await storeProcess(at);
    const through = relay(at, "w1");
    const store = openThrough(at, through);
    await warm(through, store);

    through.collect();
    store.meta.set("k", "v");
    const sent = store.sent();
    await through.close(true);

    await sent;
    expect(store.meta.get("k")).toBe("v");
    expect(await running.ended).toBe("stopped");
  });

  // Review 0.1.788 B1: a thread the project started before the release, as a Vitest `globalSetup` may.
  it("never exposes gc to a thread already running, which makes contexts throughout the release", async () => {
    const at = fresh();
    const { through, store, replaced } = logged(at);
    await written(store, "warm", "1");
    const observer = new Worker(
      `const { parentPort } = require('node:worker_threads');
       const { runInNewContext } = require('node:vm');
       let seen = 'undefined';
       const look = setInterval(() => {
         const kind = runInNewContext('typeof gc');
         if (kind !== 'undefined') seen = kind;
       }, 0);
       parentPort.on('message', () => {
         clearInterval(look);
         parentPort.postMessage({ seen, fresh: runInNewContext('typeof gc') });
       });
       parentPort.postMessage('ready');`,
      { eval: true },
    );
    await new Promise((resolve) => observer.once("message", resolve));

    through.collect();
    await until(() => replaced().length === 1, 30_000);
    await written(store, "after", "1");
    observer.postMessage("after");
    const report = await new Promise((resolve) => observer.once("message", resolve));
    await observer.terminate();

    expect(report).toEqual({ seen: "undefined", fresh: "undefined" });
    expect(runInNewContext("typeof gc")).toBe("undefined");
  });

  it("is no error when its thread is closing, closed or never started", async () => {
    const at = fresh();
    const { through, store, lines } = logged(at);
    await written(store, "warm", "1");
    const closing = through.close();
    through.collect();
    await closing;
    through.collect();

    const bad = join(at.commonDir, "bad-relay.mjs");
    writeFileSync(bad, "throw new Error('the relay did not start');\n");
    const gone = relay(at, "w2", { thread: { script: bad } });
    await new Promise((resolve) => setTimeout(resolve, 1_000));
    gone.collect();
    await gone.close();
    relay(at, "w3", { thread: null }).collect();

    // The minute's batch report only: no replacement, no failure.
    const other = lines
      .map(({ line }) => line)
      .filter((line) => !line.startsWith("code store: last minute"));
    expect(other).toEqual([]);
  });
});
