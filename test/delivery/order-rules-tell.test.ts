import { afterEach, describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { isLeaving, markLeaving } from "../../src/core/delivery/leaving.js";
import { readTurn } from "../../src/core/delivery/turn.js";
import { type CommandHoldEntry, commandHoldMetaKey } from "../../src/core/scheduler/hold-rows.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { Store } from "../../src/core/types/store.js";
import { check, FILE, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus } from "./fakes.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };

let store: Store | null = null;

afterEach(() => {
  store?.close();
  store = null;
});

function appendRevision(s: Store, createdAt: number): number {
  return s.revisions.append({
    worktreeId: WT,
    createdAt,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "src/a.ts", oldHash: null, newHash: `h-${createdAt}` }],
  }).number;
}

describe("order rules: tell boundary, turn, leaving and touch (row 005-132)", () => {
  it("rule 4B: stale atRevision gate runs before startTurn and clearing leaving", async () => {
    const s = freshStore();
    store = s;
    const at = 10_000;
    setKey(s, "k1");
    const rev1 = appendRevision(s, at);
    createStateSink(s, { now: () => at }).applyResults(WT, rev1, [result(check("a"), "pass")], {
      checkpointId: null,
    });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);
    await delivery.endTurn(C1);
    s.transaction(() => markLeaving(s, C1, at));
    expect(readTurn(s, C1).turn).toBe("idle");
    expect(isLeaving(s, C1)).toBe(true);

    const rev2 = appendRevision(s, at + 1_000);
    expect(rev2).toBeGreaterThan(rev1);
    expect(await delivery.onToolBoundary(C1, { atRevision: rev1 })).toBeNull();

    expect(readTurn(s, C1).turn).toBe("idle");
    expect(isLeaving(s, C1)).toBe(true);
  });

  it("rule 6: non-Stop heard-from delivery clears leaving; Stop and waiter keep it", async () => {
    const s = freshStore();
    store = s;
    let at = 10_000;
    setKey(s, "k1", { file: FILE });
    const sink = createStateSink(s, { now: () => at });
    const a = check("a", FILE);
    sink.applyResults(WT, 1, [result(a, "pass")], { checkpointId: null });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);

    // Put consumer idle owing FILE, mark it leaving, then land a quiet pass so the waiter enters
    // the transaction (trimming the turn) with heardFrom: false.
    setKey(s, "k1", { file: FILE, pending: "queued" });
    await delivery.endTurn(C1);
    s.transaction(() => markLeaving(s, C1, at));
    expect(isLeaving(s, C1)).toBe(true);

    at = 12_000;
    setKey(s, "k1", { file: FILE });
    sink.applyResults(WT, 2, [result(a, "pass", { revision: 2 })], { checkpointId: null });
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(readTurn(s, C1)).toMatchObject({ turn: "idle", testFiles: [] });
    expect(isLeaving(s, C1)).toBe(true);

    // A Stop delivery (heardFrom: true, stop: true) keeps the leaving mark.
    at = 14_000;
    expect(await delivery.onToolBoundary(C1, { stop: true })).toBeNull();
    expect(isLeaving(s, C1)).toBe(true);

    // A non-Stop heard-from boundary clears the leaving mark.
    at = 16_000;
    expect(await delivery.onToolBoundary(C1)).toBeNull();
    expect(isLeaving(s, C1)).toBe(false);
  });

  it("rule 39: empty waiter poll moves neither time; silent boundary moves lastSeenAt; delivery moves both", async () => {
    const s = freshStore();
    store = s;
    let at = 10_000;
    setKey(s, "k1", { file: FILE });
    const sink = createStateSink(s, { now: () => at });
    const a = check("a", FILE);
    sink.applyResults(WT, 1, [result(a, "pass")], { checkpointId: null });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);

    const afterReg = s.consumers.get(C1);
    expect(afterReg?.lastSeenAt).toBe(10_000);
    expect(afterReg?.lastDeliveredAt).toBeNull();

    // Put consumer idle owing FILE, then land a quiet pass so the waiter enters the transaction
    // (trimming its owed set) and executes the touch guard with heardFrom=false, delivered=false.
    setKey(s, "k1", { file: FILE, pending: "queued" });
    await delivery.endTurn(C1);

    at = 15_000;
    setKey(s, "k1", { file: FILE });
    sink.applyResults(WT, 2, [result(a, "pass", { revision: 2 })], { checkpointId: null });
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();
    expect(readTurn(s, C1)).toMatchObject({ turn: "idle", testFiles: [] });
    const afterEmptyWait = s.consumers.get(C1);
    expect(afterEmptyWait?.lastSeenAt).toBe(10_000);
    expect(afterEmptyWait?.lastDeliveredAt).toBeNull();

    // Silent boundary moves lastSeenAt only.
    at = 20_000;
    expect(await delivery.onToolBoundary(C1)).toBeNull();
    const afterSilent1 = s.consumers.get(C1);
    expect(afterSilent1?.lastSeenAt).toBe(20_000);
    expect(afterSilent1?.lastDeliveredAt).toBeNull();

    // A delivery moves both lastSeenAt and lastDeliveredAt.
    at = 30_000;
    sink.applyResults(WT, 3, [result(a, "fail", { revision: 3 })], { checkpointId: null });
    const delta = await delivery.onToolBoundary(C1);
    expect(delta?.entries.map((e) => e.kind)).toEqual(["pass-to-fail"]);
    const afterDelivery = s.consumers.get(C1);
    expect(afterDelivery?.lastSeenAt).toBe(30_000);
    expect(afterDelivery?.lastDeliveredAt).toBe(30_000);

    // Another silent boundary moves lastSeenAt while keeping lastDeliveredAt at 30_000.
    at = 40_000;
    expect(await delivery.onToolBoundary(C1)).toBeNull();
    const afterSilent2 = s.consumers.get(C1);
    expect(afterSilent2?.lastSeenAt).toBe(40_000);
    expect(afterSilent2?.lastDeliveredAt).toBe(30_000);
  });

  it("rule 16 (holds half): peek and waiter do not read or consume hold changes", async () => {
    const s = freshStore();
    store = s;
    let at = 10_000;
    setKey(s, "k1", { file: FILE });
    s.worktrees.upsert({
      id: WT,
      root: `/repo/${WT}`,
      commonDir: "/repo/.git",
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    s.worktrees.setDaemon(WT, {
      socketPath: "/run/squeal.sock",
      startedAt: 1,
      heartbeatAt: at,
      heartbeatIntervalMs: 60_000,
      squealVersion: "0.0.0-test",
      token: "live",
    });
    const sink = createStateSink(s, { now: () => at });
    const a = check("a", FILE);
    sink.applyResults(WT, 1, [result(a, "pass")], { checkpointId: null });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);

    // Start a command hold, then run a peek and a waiter poll that enters the transaction.
    at = 11_000;
    const hold: CommandHoldEntry = {
      token: "t1",
      since: at,
      until: at + 600_000,
      command: "pnpm test",
      wrapper: null,
      child: null,
    };
    s.meta.set(commandHoldMetaKey(WT), JSON.stringify({ v: 1, entries: [hold] }));

    expect(await delivery.peek(C1, { kinds: ["pass-to-fail"] })).toBeNull();

    setKey(s, "k1", { file: FILE, pending: "queued" });
    await delivery.endTurn(C1);
    at = 12_000;
    setKey(s, "k1", { file: FILE });
    sink.applyResults(WT, 2, [result(a, "pass", { revision: 2 })], { checkpointId: null });
    expect(await delivery.waitForDelta(C1, { timeoutMs: 0 })).toBeNull();

    // The next tool boundary still receives the hold start.
    const delta = await delivery.onToolBoundary(C1);
    expect(delta?.holds).toEqual([
      expect.objectContaining({
        kind: "on-hold",
        hold: expect.objectContaining({ cause: "command", command: "pnpm test" }),
      }),
    ]);
  });
});
