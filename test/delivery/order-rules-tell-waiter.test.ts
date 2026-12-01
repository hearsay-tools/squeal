import { afterEach, describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { readTurn, startTurn } from "../../src/core/delivery/turn.js";
import { trustedMark } from "../../src/core/delivery/view-mark.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { relevantStates } from "../../src/core/store/view-seed.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { check, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fakeCommonDir, open } from "../store/helpers.js";
import { fixedStatus } from "./fakes.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const F1: TestFileRef = { project: "", path: "src/f1.test.ts" };
const F2: TestFileRef = { project: "", path: "src/f2.test.ts" };
const NONE = { checkpointId: null };

const stores: Store[] = [];

function track(s: Store): Store {
  stores.push(s);
  return s;
}

afterEach(() => {
  while (stores.length > 0) stores.pop()?.close();
});

function wrapStore(
  targetStore: Store,
  hooks: {
    readonly onRepoCall?: (repo: string, method: string) => void;
    readonly afterTransaction?: () => void;
  },
): Store {
  const wrapRepo = (name: string, repo: object) =>
    new Proxy(repo, {
      get(target, method, receiver) {
        const value = Reflect.get(target, method, receiver);
        if (typeof value !== "function") return value;
        return (...args: unknown[]) => {
          const out = value.apply(target, args);
          hooks.onRepoCall?.(name, String(method));
          return out;
        };
      },
    });
  return new Proxy(targetStore, {
    get(target, property, receiver) {
      const value = Reflect.get(target, property, receiver);
      if (property === "transaction" && typeof value === "function") {
        return (fn: () => unknown) => {
          const out = value.call(target, fn);
          hooks.afterTransaction?.();
          return out;
        };
      }
      return typeof value === "object" && value !== null && typeof property === "string"
        ? wrapRepo(property, value)
        : value;
    },
  });
}

describe("order rules: waiter tell sequence (row 005-132)", () => {
  it("rule 7: waiter delivers nothing when a turn starts between precheck and transaction", async () => {
    const s = track(freshStore());
    setKey(s, "k1", { file: F1 });
    const sink = createStateSink(s, { now: () => 10_000 });
    const a = check("a", F1);
    sink.applyResults(WT, 1, [result(a, "pass")], NONE);

    const setup = createDelivery(s, { status: fixedStatus(), now: () => 10_000 });
    await setup.register(C1);
    setKey(s, "k1", { file: F1, pending: "queued" });
    await setup.endTurn(C1);

    // Land a failure on the owed file so the precheck decides there is news to deliver.
    setKey(s, "k1", { file: F1 });
    sink.applyResults(WT, 2, [result(a, "fail", { revision: 2 })], NONE);

    // When the precheck's plan() reads revisions.latest (after precheck's select() already read
    // turn === "idle"), start the consumer's turn before the transaction begins.
    let started = false;
    const proxied = wrapStore(s, {
      onRepoCall: (repo, method) => {
        if (!started && repo === "revisions" && method === "latest") {
          started = true;
          s.transaction(() => startTurn(s, C1));
        }
      },
    });
    const delivery = createDelivery(proxied, { status: fixedStatus(), now: () => 11_000 });
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(started).toBe(true);
    expect(readTurn(s, C1).turn).toBe("in-turn");
  });

  it("rule 8A: waiter trim sees a pending pass of an owed file though consumer holds a trusted mark", async () => {
    const s = track(freshStore());
    setKey(s, "k1", { file: F1 });
    setKey(s, "k2", { file: F2 });
    const sink = createStateSink(s, { now: () => 10_000 });
    const c1 = check("c1", F1);
    const c2 = check("c2", F2);
    sink.applyResults(WT, 1, [result(c1, "pass"), result(c2, "pass")], NONE);

    const delivery = createDelivery(s, { status: fixedStatus(), now: () => 10_000 });
    await delivery.register(C1);

    const mark = trustedMark(s, C1);
    if (mark === null) throw new Error("expected trusted mark");

    // Mark c1 as pass + pending (with F1's key row not pending) and F2 as queued so endTurn owes
    // both F1 and F2. relevantStates omits c1 because outcome === "pass", no view row, born <= mark.
    const c1State = s.knownStates.get(WT, c1);
    if (c1State === null) throw new Error("expected c1 state");
    s.knownStates.upsertMany([{ ...c1State, validity: "pending" }]);
    setKey(s, "k2", { file: F2, pending: "queued" });
    expect(relevantStates(s, C1, mark.mark)).toEqual([]);

    await delivery.endTurn(C1);
    expect(readTurn(s, C1)).toMatchObject({
      turn: "idle",
      testFiles: [testFileId(F1), testFileId(F2)].sort(),
    });

    // F2 finishes with a quiet pass -> waiter enters the transaction to trim F2, and must keep F1.
    setKey(s, "k2", { file: F2 });
    sink.applyResults(WT, 2, [result(c2, "pass", { revision: 2 })], NONE);
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(readTurn(s, C1)).toMatchObject({
      turn: "idle",
      testFiles: [testFileId(F1)],
    });

    // F1 then fails -> waiter still wakes for F1.
    sink.applyResults(WT, 3, [result(c1, "fail", { revision: 3 })], NONE);
    const delta = await delivery.waitForDelta(C1, { timeoutMs: 0 });
    expect(delta?.entries.map((e) => [e.kind, e.check.testPath])).toEqual([
      ["pass-to-fail", F1.path],
    ]);
  });

  it("rule 41: waiter delivery starts a turn", async () => {
    const s = track(freshStore());
    setKey(s, "k1", { file: F1 });
    const sink = createStateSink(s, { now: () => 10_000 });
    const a = check("a", F1);
    sink.applyResults(WT, 1, [result(a, "pass")], NONE);

    const delivery = createDelivery(s, { status: fixedStatus(), now: () => 10_000 });
    await delivery.register(C1);
    setKey(s, "k1", { file: F1, pending: "queued" });
    await delivery.endTurn(C1);
    expect(readTurn(s, C1).turn).toBe("idle");

    setKey(s, "k1", { file: F1 });
    sink.applyResults(WT, 2, [result(a, "fail", { revision: 2 })], NONE);
    const delta = await delivery.waitForDelta(C1, { timeoutMs: 0 });
    expect(delta?.entries.map((e) => e.kind)).toEqual(["pass-to-fail"]);
    expect(readTurn(s, C1).turn).toBe("in-turn");
  });

  it("rule 79: concurrent second-connection commit during empty poll is seen next poll; without one, next poll reads only the change marker", async () => {
    const commonDir = fakeCommonDir();
    const s = track(open(commonDir));
    const other = track(open(commonDir));

    setKey(s, "k1", { file: F1 });
    setKey(s, "k2", { file: F2 });
    const sink = createStateSink(s, { now: () => 10_000 });
    const c1 = check("c1", F1);
    const c2 = check("c2", F2);
    sink.applyResults(WT, 1, [result(c1, "pass"), result(c2, "pass")], NONE);

    const setup = createDelivery(s, { status: fixedStatus(), now: () => 10_000 });
    await setup.register(C1);
    setKey(s, "k1", { file: F1, pending: "queued" });
    setKey(s, "k2", { file: F2, pending: "queued" });
    await setup.endTurn(C1);

    // Part A: without a second-connection commit, an empty poll that writes a trimmed turn stores
    // its own write's marker so the very next poll skips all repository reads.
    setKey(s, "k2", { file: F2 });
    sink.applyResults(WT, 2, [result(c2, "pass", { revision: 2 })], NONE);

    let repoCalls = 0;
    let injectCommit = false;
    const watched = wrapStore(s, {
      onRepoCall: () => {
        repoCalls++;
      },
      afterTransaction: () => {
        if (!injectCommit) return;
        injectCommit = false;
        setKey(other, "k1", { file: F1 });
        createStateSink(other, { now: () => 12_000 }).applyResults(
          WT,
          4,
          [result(c1, "fail", { revision: 4 })],
          NONE,
        );
      },
    });

    const delivery = createDelivery(watched, { status: fixedStatus(), now: () => 11_000 });
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(readTurn(s, C1)).toMatchObject({ turn: "idle", testFiles: [testFileId(F1)] });

    repoCalls = 0;
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(repoCalls).toBe(0);

    // Part B: re-queue F2 so the next empty poll enters the transaction to trim F2; right after
    // that transaction commits (before deliverIdle reads `after`), `other` commits F1 failing.
    // The next poll must not skip on `after` and must deliver F1's failure.
    setKey(s, "k1", { file: F1, pending: "queued" });
    setKey(s, "k2", { file: F2, pending: "queued" });
    await setup.endTurn(C1);
    setKey(s, "k2", { file: F2 });
    sink.applyResults(WT, 3, [result(c2, "pass", { revision: 3 })], NONE);

    injectCommit = true;
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(injectCommit).toBe(false);

    const delta = await delivery.waitForDelta(C1, { timeoutMs: 0 });
    expect(delta?.entries.map((e) => [e.kind, e.check.testPath])).toEqual([
      ["pass-to-fail", F1.path],
    ]);
  });
});
