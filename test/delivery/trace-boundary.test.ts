import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { addCommandHold } from "../../src/core/scheduler/hold-rows.js";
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

function baseListed() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  return { raw, sink };
}

const registerInTurn = (raw: Store) =>
  createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
    atStart: true,
    inTurn: true,
  });

describe("store trace: tool boundary (row 005-131)", () => {
  it("in a turn with nothing new", async () => {
    const { raw } = baseListed();
    await registerInTurn(raw);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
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

  it("with a new failure", async () => {
    const { raw, sink } = baseListed();
    await registerInTurn(raw);
    sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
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

  it("with only a daemon that went down", async () => {
    const { raw } = baseListed();
    await registerInTurn(raw);
    raw.worktrees.setDaemon(WT, null);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonStopped | meta.get daemonHandoff | meta.get daemonRest | worktrees.get
        consumers.list | meta.get livenessTold | meta.set livenessTold | meta.get commitReports | meta.get edits | revisions.latest
        consumers.touch | knownStates.list | meta.get revisionTold | worktrees.get | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get commandHold | meta.get daemonStopped | meta.get daemonRest | meta.get daemonHandoff
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold | meta.get countsOwed | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: { ...LISTED_HEADER, daemon: { state: "down", since: T0 } },
      label: "transitions",
      entries: [],
      stillFailing: [],
      liveness: { state: "down", since: T0 },
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      livenessTold: { [SLOT]: { state: "gone", notes: [] } },
    });
  });

  it("with only a hold that started", async () => {
    const { raw } = baseListed();
    await registerInTurn(raw);
    const entry = {
      token: "h1",
      since: T0 + 500,
      until: T0 + 60_000,
      command: "pnpm build",
      wrapper: null,
      child: null,
    };
    addCommandHold(raw, WT, entry);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold | consumers.list | meta.get holdTold | meta.set holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold | meta.get countsOwed | commit
      `),
    );
    const hold = {
      cause: "command" as const,
      since: T0 + 500,
      command: "pnpm build",
      pid: null,
      until: T0 + 60_000,
    };
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: { ...LISTED_HEADER, holds: [hold] },
      label: "transitions",
      entries: [],
      stillFailing: [],
      holds: [{ kind: "on-hold", hold }],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      commandHold: { v: 1, entries: [entry] },
      holdTold: {
        [SLOT]: [
          { id: "command:h1", ended: { cause: "command", command: "pnpm build", pid: null } },
        ],
      },
    });
  });

  it("with the owed counts paid", async () => {
    const raw = freshStore();
    liveDaemonAt(raw, WT, T0);
    await registerInTurn(raw);
    setKey(raw, "k1");
    createStateSink(raw, { now: () => 1 }).applyResults(
      WT,
      0,
      [result(A, "fail", { revision: 0 })],
      NONE,
    );
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.get | meta.get turn | meta.get leaving | now | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select sqlite_master | sql select known_states
        views.list | revisions.latest | meta.get viewMark
        sql select sqlite_master | sql select sqlite_sequence | sql select state_born
        meta.get baselineFindings | transitions.history | views.removeMany | sql select sqlite_master | sql select sqlite_sequence | views.writeMany
        meta.get livenessTold | worktrees.get | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort
        worktrees.get | meta.get mergeHold | meta.get commandHold | meta.get holdTold
        meta.get commitReports | meta.get edits | revisions.latest | consumers.touch
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get registered | meta.get registered | revisions.range | worktrees.get | meta.get failureKeys
        results.byKey | meta.get registeredKeys | revisions.get | testFiles.get | meta.get flaky-checks | checks.runnersOf
        meta.get countsOwed | consumers.list | meta.get countsOwed | meta.set countsOwed | worktrees.get | meta.get editsLate | commit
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
          kind: "first-seen-fail",
          from: null,
          to: "fail",
          validity: "current",
          observedAt: 0,
          origin: { kind: "own" },
          summary: "expected 1 to be 2",
          location: { path: "src/a.ts", line: 3, column: 5 },
          beforeEdits: { outcome: "none", commit: null },
        },
      ],
      stillFailing: [A],
      countsOwed: { lookupOnly: true },
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      countsOwed: {},
      failureKeys: { [A_ID]: "k1" },
      failureProducers: { [A_ID]: { runId: "run-1", recordedAt: 1_000 } },
      registeredKeys: { snapshots: [{}], slots: { [SLOT]: 0 } },
      viewMark: { [SLOT]: { mark: 0, at: T0 } },
    });
  });

  it("for a session not registered", async () => {
    const { raw } = baseListed();
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0 + 1_000, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.onToolBoundary>>;
    try {
      payload = await d.onToolBoundary(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(calls("begin | consumers.get | commit"));
    expect(payload).toBeNull();
    expect(metaRows(raw, WT)).toEqual(DAEMON_META);
  });
});
