import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { checkIdentity } from "../../src/core/state/derive.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import { check, FILE, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus } from "./fakes.js";
import { calls, emptyHeader, liveDaemonAt, metaRows, traced, tracedClock } from "./trace-store.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const SLOT = "s1\nmain";
const T0 = 10_000;
const NONE = { checkpointId: null };
const A = check("a");
const A_ID = checkIdentity(A);
const FILE_ID = testFileId(FILE);
const BASE_ROWS = {
  daemonBootstrapped: 1,
  daemonToken: { startedAt: 1, squealVersion: "0.0.0-test", token: "live" },
  edits: { [SLOT]: { since: 0, said: false } },
  livenessTold: { [SLOT]: { state: "validating", notes: [] } },
  registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
  registeredKeys: { snapshots: [{ [FILE_ID]: "k1" }], slots: { [SLOT]: 0 } },
  revisionTold: { [SLOT]: 0 },
  turn: { [SLOT]: { turn: "in-turn" } },
  viewMark: { [SLOT]: { mark: 1, at: T0 } },
};
const IDLE_OWING = {
  turn: "idle",
  testFiles: [FILE_ID],
  newTestFiles: false,
  keys: { [FILE_ID]: "k1" },
  revision: 0,
};
const LISTED_HEADER = emptyHeader({
  counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFilesListed: true,
  daemon: { state: "alive", lastHeartbeatAt: T0 },
});

function baseListed() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  return { raw, sink };
}

describe("store trace: waiter (waitForDelta, row 005-131)", () => {
  it("in a turn", async () => {
    const { raw } = baseListed();
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
      inTurn: true,
    });
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      payload = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(
        "sql select pragma_data_version | consumers.get | meta.get turn | sql select pragma_data_version",
      ),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("idle and owed nothing", async () => {
    const { raw } = baseListed();
    const setup = createDelivery(raw, { status: fixedStatus(), now: () => T0 });
    await setup.register(C1, { atStart: true, inTurn: true });
    await setup.endTurn(C1);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      payload = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(
        "sql select pragma_data_version | consumers.get | meta.get turn | sql select pragma_data_version",
      ),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      turn: { [SLOT]: { turn: "idle", testFiles: [], newTestFiles: false, keys: {}, revision: 0 } },
    });
  });

  it("idle, a file owed and no result", async () => {
    const { raw } = baseListed();
    const setup = createDelivery(raw, { status: fixedStatus(), now: () => T0 });
    await setup.register(C1, { atStart: true, inTurn: true });
    setKey(raw, "k1", { pending: "queued" });
    await setup.endTurn(C1);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      payload = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        sql select pragma_data_version | consumers.get | meta.get turn | knownStates.list | views.list | testFileKeys.list
        meta.get turn | now | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born | meta.get baselineFindings
        sql select pragma_data_version
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual({ ...BASE_ROWS, turn: { [SLOT]: IDLE_OWING } });
  });

  it("idle, a file owed and its failure landed", async () => {
    const { raw, sink } = baseListed();
    const setup = createDelivery(raw, { status: fixedStatus(), now: () => T0 });
    await setup.register(C1, { atStart: true, inTurn: true });
    setKey(raw, "k1", { pending: "queued" });
    await setup.endTurn(C1);
    setKey(raw, "k1");
    sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      payload = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        sql select pragma_data_version | consumers.get | meta.get turn | knownStates.list | views.list | testFileKeys.list
        meta.get turn | now | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born | meta.get baselineFindings
        begin | consumers.get | now | knownStates.list | meta.get turn | testFileKeys.list | views.list
        revisions.latest | meta.get viewMark | sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | views.writeMany
        meta.get edits | revisions.latest | consumers.touch
        meta.get turn | consumers.list | meta.get turn | meta.set turn
        meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get registered | meta.get registered | revisions.range | worktrees.get | meta.get failureKeys
        results.byKey | testFiles.get | meta.get flaky-checks | checks.runnersOf | meta.get countsOwed | meta.get editsLate | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: LISTED_HEADER,
      label: "transitions",
      entries: [
        {
          check: A,
          kind: "pass-to-fail",
          from: "pass",
          to: "fail",
          validity: "current",
          observedAt: 0,
          origin: { kind: "own" },
          summary: "expected 1 to be 2",
          location: { path: "src/a.ts", line: 3, column: 5 },
        },
      ],
      stillFailing: [A],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      failureKeys: { [A_ID]: "k1" },
      failureProducers: { [A_ID]: { runId: "run-1", recordedAt: 1_000 } },
    });
  });

  it("same poll twice with nothing changed (second poll reads only the change marker)", async () => {
    const { raw } = baseListed();
    const setup = createDelivery(raw, { status: fixedStatus(), now: () => T0 });
    await setup.register(C1, { atStart: true, inTurn: true });
    setKey(raw, "k1", { pending: "queued" });
    await setup.endTurn(C1);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stopFirst = watchClock();
    let first: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      first = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stopFirst();
    }
    expect(first).toBeNull();
    expect(trace).toEqual(
      calls(`
        sql select pragma_data_version | consumers.get | meta.get turn | knownStates.list | views.list | testFileKeys.list
        meta.get turn | now | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born | meta.get baselineFindings
        sql select pragma_data_version
      `),
    );
    trace.length = 0;

    const stopSecond = watchClock();
    let second: Awaited<ReturnType<typeof d.waitForDelta>>;
    try {
      second = await d.waitForDelta(C1, { timeoutMs: 0 });
    } finally {
      stopSecond();
    }

    expect(trace).toEqual(calls("sql select pragma_data_version"));
    expect(second).toBeNull();
    expect(metaRows(raw, WT)).toEqual({ ...BASE_ROWS, turn: { [SLOT]: IDLE_OWING } });
  });
});
