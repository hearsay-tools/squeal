import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { CodeStore } from "../../src/core/code/store/types.js";
import { type Clone, clone, holdLock, openThrough, relay } from "./helpers.js";

/*
 * Spec 025 D19 (row 025-54, review 0.1.788 B2): at the daemon's idle
 * release the code-store relay's thread shrinks its own write connection
 * (`relay-shrink.ts`), on its batch chain, so between batches, never
 * during one. The relay's batches keep their order and are written once;
 * a release to a relay closing, closed or never started is nothing.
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

/** A relay whose log lines the test reads, and the code store written through it. */
function logged(at: Clone) {
  const lines: string[] = [];
  const through = relay(at, "w1", { log: (line) => lines.push(line) });
  return { through, store: openThrough(at, through), lines };
}

// Each test starts the relay thread from the sources: slow on a loaded host.
describe("the relay thread's idle release (row 025-54)", { timeout: 60_000 }, () => {
  it("writes the batch in flight and the batches after a release once each, in order", async () => {
    const at = fresh();
    const { through, store } = logged(at);
    store.transitions.append([transition(1)]);
    await store.sent();

    // No store process: the thread writes the batch itself, and waits for the lock.
    const holder = await holdLock(at, 800);
    store.transitions.append([transition(2)]);
    through.collect();
    store.transitions.append([transition(3)]);
    await store.sent();
    await holder.done;

    expect(revisions(store)).toEqual(upTo(3));
    expect(through.counts).toMatchObject({ direct: 3, failed: 0 });
  });

  it("writes each batch posted around its releases exactly once and in order", async () => {
    const at = fresh();
    const { through, store } = logged(at);

    for (let revision = 1; revision <= 30; revision++) {
      store.transitions.append([transition(revision)]);
      if (revision % 10 === 0) through.collect();
    }
    await store.sent();
    through.collect();
    store.transitions.append([transition(31)]);
    await store.sent();

    expect(revisions(store)).toEqual(upTo(31));
    expect(through.counts).toMatchObject({ direct: 31, failed: 0 });
  });

  it("is no error when its thread is closing, closed or never started", async () => {
    const at = fresh();
    const { through, store, lines } = logged(at);
    store.meta.set("warm", "1");
    await store.sent();
    through.collect();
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

    // The minute's batch report only: no failure.
    expect(lines.filter((line) => !line.startsWith("code store: last minute"))).toEqual([]);
    expect(through.counts).toMatchObject({ direct: 1, failed: 0 });
  });
});
