import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { countStopHold } from "../../src/core/delivery/turn.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { checkIdentity } from "../../src/core/state/derive.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { Store } from "../../src/core/types/store.js";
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
const DAEMON_META = {
  daemonBootstrapped: 1,
  daemonToken: { startedAt: 1, squealVersion: "0.0.0-test", token: "live" },
};
const BASE_ROWS = {
  ...DAEMON_META,
  edits: { [SLOT]: { since: 0, said: false } },
  livenessTold: { [SLOT]: { state: "validating", notes: [] } },
  registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
  registeredKeys: { snapshots: [{ [FILE_ID]: "k1" }], slots: { [SLOT]: 0 } },
  revisionTold: { [SLOT]: 0 },
  turn: { [SLOT]: { turn: "in-turn" } },
  viewMark: { [SLOT]: { mark: 1, at: T0 } },
};
const LISTED_HEADER = emptyHeader({
  counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFilesListed: true,
  daemon: { state: "alive", lastHeartbeatAt: T0 },
});
const FAIL_DELTA = {
  schemaVersion: 1,
  consumer: C1,
  header: LISTED_HEADER,
  label: "transitions" as const,
  entries: [
    {
      check: A,
      kind: "pass-to-fail" as const,
      from: "pass" as const,
      to: "fail" as const,
      validity: "current" as const,
      observedAt: 0,
      origin: { kind: "own" as const },
      summary: "expected 1 to be 2",
      location: { path: "src/a.ts", line: 3, column: 5 },
    },
  ],
  stillFailing: [A],
};

function baseListed() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  return { raw, sink };
}

const register = (raw: Store, inTurn = true) =>
  createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
    atStart: true,
    ...(inTurn ? { inTurn: true } : {}),
  });

describe("store trace: Stop, prompt, peek and endTurn (row 005-131)", () => {
  it("Stop: nothing new", async () => {
    const { raw } = baseListed();
    await register(raw);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1, { stop: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch | commit
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("Stop: a new failure", async () => {
    const { raw, sink } = baseListed();
    await register(raw);
    sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1, { stop: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get registered | meta.get registered | revisions.range | worktrees.get | meta.get failureKeys
        results.byKey | testFiles.get | meta.get flaky-checks | checks.runnersOf
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        meta.get countsOwed | meta.get editsLate | commit
      `),
    );
    expect(payload).toEqual(FAIL_DELTA);
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      failureKeys: { [A_ID]: "k1" },
      failureProducers: { [A_ID]: { runId: "run-1", recordedAt: 1_000 } },
    });
  });

  it("Stop: a liveness change with no transition (daemon came back, stays silent)", async () => {
    const raw = freshStore();
    setKey(raw, "k1");
    createStateSink(raw, { now: () => 1 }).applyResults(
      WT,
      0,
      [result(A, "pass", { revision: 0 })],
      NONE,
    );
    await register(raw);
    liveDaemonAt(raw, WT, T0 + 500);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1, { stop: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch | commit
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      livenessTold: { [SLOT]: { state: "gone", notes: [] } },
      registered: { [SLOT]: 0 },
    });
  });

  it("Stop: atRevision not the latest", async () => {
    const { raw } = baseListed();
    await register(raw);
    raw.revisions.append({
      worktreeId: WT,
      createdAt: T0 + 100,
      head: null,
      dirty: true,
      trigger: "watch",
      changes: [{ path: "src/a.ts", oldHash: null, newHash: "h1" }],
    });
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1, { stop: true, atRevision: 0 });
    } finally {
      stop();
    }

    expect(trace).toEqual(calls("begin | consumers.get | revisions.latest | commit"));
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("Prompt (startTurn): nothing new", async () => {
    const { raw } = baseListed();
    await register(raw, false);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.startTurn>>;
    try {
      payload = await d.startTurn(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        meta.get turn | begin | consumers.get | meta.get turn | meta.get turn | consumers.list | meta.get turn | meta.set turn
        meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch | commit
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("Prompt (startTurn): after a Stop hold was counted", async () => {
    const { raw } = baseListed();
    await register(raw);
    raw.transaction(() => countStopHold(raw, C1));
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.startTurn>>;
    try {
      payload = await d.startTurn(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        meta.get turn | begin | meta.get turn | meta.get turn | consumers.list | meta.get turn | meta.set turn | commit
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch | commit
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("peek: nothing", async () => {
    const { raw } = baseListed();
    await register(raw);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.peek>>;
    try {
      payload = await d.peek(C1, { kinds: ["pass-to-fail"] });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | views.writeMany
        consumers.touch | commit
      `),
    );
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(BASE_ROWS);
  });

  it("peek: a pass-to-fail", async () => {
    const { raw, sink } = baseListed();
    await register(raw);
    sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.peek>>;
    try {
      payload = await d.peek(C1, { kinds: ["pass-to-fail"] });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | views.writeMany
        meta.get edits | revisions.latest | consumers.touch
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get registered | meta.get registered | revisions.range | worktrees.get | meta.get failureKeys
        results.byKey | testFiles.get | meta.get flaky-checks | checks.runnersOf | meta.get countsOwed | meta.get editsLate | commit
      `),
    );
    expect(payload).toEqual(FAIL_DELTA);
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      failureKeys: { [A_ID]: "k1" },
      failureProducers: { [A_ID]: { runId: "run-1", recordedAt: 1_000 } },
    });
  });

  it("endTurn: without handoff", async () => {
    const { raw } = baseListed();
    await register(raw);
    setKey(raw, "k1", { pending: "queued" });
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.endTurn>>;
    try {
      payload = await d.endTurn(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | knownStates.list | now | views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born | meta.get baselineFindings
        testFileKeys.list | revisions.latest | meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get | meta.get optimizerOff | meta.get remoteSummary
        meta.get turn | consumers.list | meta.get turn | meta.set turn | commit
      `),
    );
    expect(payload).toBe(true);
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      turn: {
        [SLOT]: {
          turn: "idle",
          testFiles: [FILE_ID],
          newTestFiles: false,
          keys: { [FILE_ID]: "k1" },
          revision: 0,
        },
      },
    });
  });

  it("endTurn: with handoff", async () => {
    const { raw } = baseListed();
    await register(raw);
    setKey(raw, "k1", { pending: "queued" });
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.endTurn>>;
    try {
      payload = await d.endTurn(C1, { handoff: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | knownStates.list | now | views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born | meta.get baselineFindings
        testFileKeys.list | revisions.latest | meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get | meta.get optimizerOff | meta.get remoteSummary
        meta.get turn | consumers.list | meta.get turn | meta.set turn | commit
      `),
    );
    expect(payload).toBe(true);
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      turn: {
        [SLOT]: {
          turn: "idle",
          testFiles: [FILE_ID],
          newTestFiles: false,
          keys: { [FILE_ID]: "k1" },
          revision: 0,
          handoff: { at: T0 + 1_000 },
        },
      },
    });
  });
});
