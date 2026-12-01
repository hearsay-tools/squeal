import { afterEach, describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import {
  type CommandHoldEntry,
  commandHoldMetaKey,
  mergeHoldMetaKey,
} from "../../src/core/scheduler/hold-rows.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { Store } from "../../src/core/types/store.js";
import { check, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus } from "./fakes.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const NONE = { checkpointId: null };

let store: Store | null = null;

afterEach(() => {
  store?.close();
  store = null;
});

function setLiveDaemon(s: Store, at: number): void {
  if (s.worktrees.get(WT) === null) {
    s.worktrees.upsert({
      id: WT,
      root: `/repo/${WT}`,
      commonDir: "/repo/.git",
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
  }
  s.worktrees.setDaemon(WT, {
    socketPath: "/run/squeal.sock",
    startedAt: 1,
    heartbeatAt: at,
    heartbeatIntervalMs: 60_000,
    squealVersion: "0.0.0-test",
    token: "live",
  });
}

function setCommandHold(s: Store, at: number, command: string): void {
  const entry: CommandHoldEntry = {
    token: "t1",
    since: at,
    until: at + 600_000,
    command,
    wrapper: null,
    child: null,
  };
  s.meta.set(commandHoldMetaKey(WT), JSON.stringify({ v: 1, entries: [entry] }));
}

describe("order rules: Stop liveness and hold actions at createDelivery (row 005-132)", () => {
  it("rule 14: beside a transition, Stop tells a non-action command hold and liveness recovery too", async () => {
    const s = freshStore();
    store = s;
    let at = 10_000;
    setKey(s, "k1");
    setLiveDaemon(s, at);
    const sink = createStateSink(s, { now: () => at });
    const a = check("a");
    sink.applyResults(WT, 1, [result(a, "pass")], NONE);
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);

    // Command hold start alone is silent at Stop (non-action), but beside a transition it is told.
    at = 11_000;
    setCommandHold(s, at, "pnpm test");
    sink.applyResults(WT, 2, [result(a, "fail", { revision: 2 })], NONE);
    const withHold = await delivery.onToolBoundary(C1, { stop: true });
    expect(withHold?.entries.map((e) => e.kind)).toEqual(["pass-to-fail"]);
    expect(withHold?.holds).toEqual([
      expect.objectContaining({
        kind: "on-hold",
        hold: expect.objectContaining({ cause: "command", command: "pnpm test" }),
      }),
    ]);

    // Daemon goes down (action -> told at Stop), then recovers (non-action) beside a FAIL -> PASS.
    at = 12_000;
    s.worktrees.setDaemon(WT, null);
    const down = await delivery.onToolBoundary(C1, { stop: true });
    expect(down?.liveness?.state).toBe("down");

    at = 13_000;
    setLiveDaemon(s, at);
    sink.applyResults(WT, 3, [result(a, "pass", { revision: 3 })], NONE);
    const recovered = await delivery.onToolBoundary(C1, { stop: true });
    expect(recovered?.entries.map((e) => e.kind)).toEqual(["fail-to-pass"]);
    expect(recovered?.liveness?.state).toBe("alive");
  });

  it("rule 15: a merge hold start or daemon down names an action and is told at Stop without transitions", async () => {
    const s = freshStore();
    store = s;
    let at = 10_000;
    setKey(s, "k1");
    setLiveDaemon(s, at);
    createStateSink(s, { now: () => at }).applyResults(WT, 1, [result(check("a"), "pass")], NONE);
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });
    await delivery.register(C1);

    // Merge hold start is told at Stop alone.
    at = 11_000;
    s.meta.set(
      mergeHoldMetaKey(WT),
      JSON.stringify({ v: 1, since: at, revision: 1, paths: ["src/a.ts"], count: 1 }),
    );
    const mergeDelta = await delivery.onToolBoundary(C1, { stop: true });
    expect(mergeDelta?.entries).toEqual([]);
    expect(mergeDelta?.holds).toEqual([
      expect.objectContaining({
        kind: "on-hold",
        hold: expect.objectContaining({ cause: "merge", paths: ["src/a.ts"], pathCount: 1 }),
      }),
    ]);

    // Daemon down is told at Stop alone.
    at = 12_000;
    s.worktrees.setDaemon(WT, null);
    const downDelta = await delivery.onToolBoundary(C1, { stop: true });
    expect(downDelta?.entries).toEqual([]);
    expect(downDelta?.liveness?.state).toBe("down");
  });
});
