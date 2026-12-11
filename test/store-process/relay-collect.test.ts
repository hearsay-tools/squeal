import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { Worker } from "node:worker_threads";
import { afterEach, describe, expect, it } from "vitest";
import type { CodeStore } from "../../src/core/code/store/types.js";
import { type Clone, clone, holdLock, openThrough, relay, until } from "./helpers.js";

/*
 * Spec 025 D17 (row 025-54): at each idle last-resort GC the daemon's
 * code-store relay thread runs one last-resort GC of its own, between
 * batches, never during one. Its garbage after a start or a burst (150 to
 * 180 MiB, research `idle-daemon-ram.md` 1) goes at the daemon's idle GC,
 * not when V8's own memory reducer gets to it minutes later. `gc` reaches
 * the thread without being exposed to Vitest's threads (row 011-69).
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

/** The relay thread's GC line: `from <before> to <after> MiB` of its heap in use. */
const COLLECTED = /relay thread's last-resort GC took its heap in use from (\d+) to (\d+) MiB/;

/** A relay whose log lines, and the batches settled when each came, the test reads. */
function logged(at: Clone) {
  const lines: { readonly line: string; readonly settled: number }[] = [];
  const through = relay(at, "w1", {
    log: (line) => lines.push({ line, settled: through.counts.direct + through.counts.sent }),
  });
  const store = openThrough(at, through);
  const collects = () => lines.filter(({ line }) => COLLECTED.test(line));
  return { through, store, lines, collects };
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

/** A write through the relay, settled once `sent` resolves. */
async function written(store: CodeStore, key: string, value: string): Promise<void> {
  store.meta.set(key, value);
  await store.sent();
}

// Each test starts the relay thread from the sources: slow on a loaded host.
describe("the relay thread collects at the daemon's idle GC (row 025-54)", {
  timeout: 60_000,
}, () => {
  it("collects once, after the batch in flight settled, and before the batch posted after it", async () => {
    const at = fresh();
    const { through, store, collects } = logged(at);
    await written(store, "warm", "1");
    // The first collect lends the thread `gc` while it is idle.
    through.collect();
    await until(() => collects().length === 1);

    // No store process: the relay thread writes the batch itself, and waits for the lock.
    const holder = await holdLock(at, 800);
    store.meta.set("a", "1");
    through.collect();
    store.meta.set("b", "2");
    await store.sent();
    await holder.done;
    await until(() => collects().length === 2);

    // Warm, then `a` settled before the second GC; `b` after it.
    expect(collects().map(({ settled }) => settled)).toEqual([1, 2]);
    expect(through.counts).toMatchObject({ direct: 3, failed: 0 });
    expect(store.meta.get("a")).toBe("1");
    expect(store.meta.get("b")).toBe("2");
  });

  it("writes each batch posted around its collects exactly once and in order", async () => {
    const at = fresh();
    const { through, store, collects } = logged(at);
    await written(store, "warm", "1");

    for (let revision = 1; revision <= 30; revision++) {
      store.transitions.append([transition(revision)]);
      if (revision % 10 === 0) through.collect();
    }
    await store.sent();
    await until(() => collects().length === 3);

    // Rows in the order written: one per batch, in the order posted.
    const rows = store.transitions.history("w1", transition(0).check);
    expect(rows.map((row) => row.revision)).toEqual(Array.from({ length: 30 }, (_, i) => i + 1));
    expect(through.counts).toMatchObject({ direct: 31, failed: 0 });
  });

  it("gives back the thread's garbage: its heap in use drops after a large batch is written", async () => {
    const at = fresh();
    const { through, store, collects } = logged(at);
    // Three 32 MiB values: each crosses to the thread, is encoded and bound, then is garbage.
    for (const key of ["x", "y", "z"]) await written(store, key, key.repeat(32 * 2 ** 20));

    through.collect();
    await until(() => collects().length === 1);

    const [, before, after] = COLLECTED.exec(collects()[0]?.line ?? "") ?? [];
    console.log(`relay thread heap in use: ${before} to ${after} MiB`);
    // Measured 45 to 9 MiB on Node 26: the last value's copies are still in the heap.
    expect(Number(before) - Number(after)).toBeGreaterThanOrEqual(24);
    expect(Number(after)).toBeLessThan(16);
  });

  it("keeps gc hidden from contexts made after it, as the daemon's own idle GC does", async () => {
    const at = fresh();
    const { through, store, collects } = logged(at);
    await written(store, "warm", "1");

    through.collect();
    through.collect();
    await until(() => collects().length === 2);

    expect(runInNewContext("typeof gc")).toBe("undefined");
    const later = new Worker("require('node:worker_threads').parentPort.postMessage(typeof gc)", {
      eval: true,
    });
    const seen = await new Promise((resolve) => later.once("message", resolve));
    await later.terminate();
    expect(seen).toBe("undefined");
  });

  it("is no error when its thread is closing, closed or never started", async () => {
    const at = fresh();
    const { through, store, lines } = logged(at);
    await written(store, "warm", "1");
    through.collect();
    const closing = through.close();
    through.collect();
    await closing;
    through.collect();

    const bad = join(at.commonDir, "bad-relay.mjs");
    writeFileSync(bad, "throw new Error('the relay did not start');\n");
    const gone = relay(at, "w2", { thread: { script: bad } });
    await new Promise((resolve) => setTimeout(resolve, 1_000));
    const started = performance.now();
    gone.collect();
    expect(performance.now() - started).toBeLessThan(50);
    relay(at, "w3", { thread: null }).collect();

    // Its GC lines and the minute's batch report only: no failure, no missing `gc`.
    const other = lines
      .map(({ line }) => line)
      .filter((line) => !COLLECTED.test(line) && !line.startsWith("code store: last minute"));
    expect(other).toEqual([]);
  });
});
