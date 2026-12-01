import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import { check, FILE, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus } from "./fakes.js";
import { calls, emptyHeader, liveDaemonAt, metaRows, traced, tracedClock } from "./trace-store.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const SLOT = "s1\nmain";
const T0 = 10_000;
const NONE = { checkpointId: null };
const DAEMON_META = {
  daemonBootstrapped: 1,
  daemonToken: { startedAt: 1, squealVersion: "0.0.0-test", token: "live" },
};
const ALIVE_HEADER = emptyHeader({ daemon: { state: "alive", lastHeartbeatAt: T0 } });
const LISTED_HEADER = emptyHeader({
  counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFilesListed: true,
  daemon: { state: "alive", lastHeartbeatAt: T0 },
});

function listedStore() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  createStateSink(raw, { now: () => 1 }).applyResults(
    WT,
    0,
    [result(check("a"), "pass", { revision: 0 })],
    NONE,
  );
  return raw;
}

describe("store trace: register (row 005-131)", () => {
  it("fresh session with no daemon", async () => {
    const raw = freshStore();
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1, { atStart: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | consumers.register
        meta.get registrationOwed | consumers.list | meta.get stopWait | meta.get leaving | meta.get testCommandDenied
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range | meta.get daemonStopped
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | meta.set countsOwed
        worktrees.get | consumers.list | meta.get holdTold | worktrees.get
        meta.get registeredLeft | consumers.list | meta.get registered | meta.set registered
        meta.get registered | meta.get registeredLeft | meta.get registeredKeys | testFileKeys.list | meta.set registeredKeys
        consumers.list | meta.get edits | meta.set edits
        consumers.list | meta.get turn | consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: emptyHeader(),
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      countsOwed: { [SLOT]: true },
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "gone", notes: [] } },
      registered: { [SLOT]: 0 },
      registeredKeys: { snapshots: [{}], slots: { [SLOT]: 0 } },
      revisionTold: { [SLOT]: 0 },
      viewMark: { [SLOT]: { mark: 0, at: T0 } },
    });
  });

  it("fresh session with a live daemon that listed test files", async () => {
    const raw = listedStore();
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1, { atStart: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | consumers.register
        meta.get registrationOwed | consumers.list | meta.get stopWait | meta.get leaving | meta.get testCommandDenied
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | worktrees.get | meta.get mergeHold | meta.get commandHold
        consumers.list | meta.get holdTold | worktrees.get | meta.get daemonBootstrapped
        meta.get registeredLeft | consumers.list | meta.get registered | meta.set registered
        meta.get registered | meta.get registeredLeft | meta.get registeredKeys | testFileKeys.list | meta.set registeredKeys
        consumers.list | meta.get edits | meta.set edits
        consumers.list | meta.get turn | consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: LISTED_HEADER,
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...DAEMON_META,
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "validating", notes: [] } },
      registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
      registeredKeys: { snapshots: [{ [testFileId(FILE)]: "k1" }], slots: { [SLOT]: 0 } },
      revisionTold: { [SLOT]: 0 },
      viewMark: { [SLOT]: { mark: 1, at: T0 } },
    });
  });

  it("session still registered (second register)", async () => {
    const raw = listedStore();
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
    });
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, {
      status: fixedStatus(),
      now: tracedClock(T0 + 1_000, trace),
    });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | views.list | consumers.register
        meta.get registrationOwed | consumers.list | meta.get stopWait | meta.get leaving
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | worktrees.get | meta.get mergeHold | meta.get commandHold
        consumers.list | meta.get holdTold
        consumers.list | meta.get turn | consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: LISTED_HEADER,
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...DAEMON_META,
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "validating", notes: [] } },
      registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
      registeredKeys: { snapshots: [{ [testFileId(FILE)]: "k1" }], slots: { [SLOT]: 0 } },
      revisionTold: { [SLOT]: 0 },
      viewMark: { [SLOT]: { mark: 1, at: T0 + 1_000 } },
    });
  });

  it("session that unregistered and registers again (takes up parked registration)", async () => {
    const raw = listedStore();
    const setup = createDelivery(raw, { status: fixedStatus(), now: () => T0 });
    await setup.register(C1, { atStart: true });
    await setup.unregister(C1);
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, {
      status: fixedStatus(),
      now: tracedClock(T0 + 1_000, trace),
    });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1, { atStart: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | consumers.register
        meta.get registrationOwed | consumers.list | meta.get stopWait | meta.get leaving | meta.get testCommandDenied
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | worktrees.get | meta.get mergeHold | meta.get commandHold
        consumers.list | meta.get holdTold | worktrees.get | meta.get daemonBootstrapped
        meta.get registeredLeft | meta.get registeredLeft | meta.set registeredLeft
        consumers.list | meta.get registered | meta.set registered
        meta.get registered | meta.get registeredLeft | meta.get registeredKeys | meta.set registeredKeys
        consumers.list | meta.get edits | meta.set edits | meta.get uncoveredTold
        consumers.list | meta.get turn | consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: LISTED_HEADER,
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...DAEMON_META,
      departed: T0,
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "validating", notes: [] } },
      registered: { [SLOT]: { since: 0, gaps: [[0, 0]], scanned: 1 } },
      registeredKeys: { snapshots: [{ [testFileId(FILE)]: "k1" }], slots: { [SLOT]: 0 } },
      registeredLeft: {},
      revisionTold: { [SLOT]: 0 },
      viewMark: { [SLOT]: { mark: 1, at: T0 + 1_000 } },
    });
  });

  it("register with inTurn: true", async () => {
    const raw = freshStore();
    liveDaemonAt(raw, WT, T0);
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1, { inTurn: true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | consumers.register
        meta.get registrationOwed | consumers.list | meta.get stopWait | meta.get leaving
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | meta.set countsOwed
        worktrees.get | meta.get mergeHold | meta.get commandHold | consumers.list | meta.get holdTold | worktrees.get
        meta.get registeredLeft | consumers.list | meta.get registered | meta.set registered
        meta.get registered | meta.get registeredLeft | meta.get registeredKeys | testFileKeys.list | meta.set registeredKeys
        consumers.list | meta.get edits | meta.set edits
        meta.get turn | consumers.list | meta.get turn | meta.set turn
        consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: ALIVE_HEADER,
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...DAEMON_META,
      countsOwed: { [SLOT]: true },
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "validating", notes: [] } },
      registered: { [SLOT]: 0 },
      registeredKeys: { snapshots: [{}], slots: { [SLOT]: 0 } },
      revisionTold: { [SLOT]: 0 },
      turn: { [SLOT]: { turn: "in-turn" } },
      viewMark: { [SLOT]: { mark: 0, at: T0 } },
    });
  });

  it("register with owesText", async () => {
    const raw = freshStore();
    liveDaemonAt(raw, WT, T0);
    const { store, trace, watchClock } = traced(raw);
    const delivery = createDelivery(store, { status: fixedStatus(), now: tracedClock(T0, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof delivery.register>>;
    try {
      payload = await delivery.register(C1, { atStart: true, owesText: { primer: true } });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | now | consumers.get | consumers.register
        consumers.list | meta.get registrationOwed | meta.set registrationOwed
        consumers.list | meta.get stopWait | meta.get leaving | meta.get testCommandDenied
        sql select known_states | sql select sqlite_master | sql select sqlite_sequence | sql insert consumer_views
        consumers.list | meta.get viewMark | meta.set viewMark
        worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall
        checkpoints.lastCompletedFull | checkpoints.lastCompleted | worktrees.get
        meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold
        consumers.list | meta.get countsOwed | meta.set countsOwed
        worktrees.get | meta.get mergeHold | meta.get commandHold | consumers.list | meta.get holdTold | worktrees.get | meta.get daemonBootstrapped
        meta.get registeredLeft | consumers.list | meta.get registered | meta.set registered
        meta.get registered | meta.get registeredLeft | meta.get registeredKeys | testFileKeys.list | meta.set registeredKeys
        consumers.list | meta.get edits | meta.set edits
        consumers.list | meta.get turn | consumers.list | meta.get harnessProcess | consumers.list | meta.get consumerVersion
        worktrees.get | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: ALIVE_HEADER,
      knownFailures: [],
    });
    expect(metaRows(raw, WT)).toEqual({
      ...DAEMON_META,
      countsOwed: { [SLOT]: true },
      edits: { [SLOT]: { since: 0, said: false } },
      livenessTold: { [SLOT]: { state: "validating", notes: [] } },
      registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
      registeredKeys: { snapshots: [{}], slots: { [SLOT]: 0 } },
      registrationOwed: { [SLOT]: { primer: true } },
      revisionTold: { [SLOT]: 0 },
      viewMark: { [SLOT]: { mark: 0, at: T0 } },
    });
  });
});
