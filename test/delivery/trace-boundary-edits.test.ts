import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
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
const PENDING_HEADER = emptyHeader({
  revision: 1,
  changedPaths: ["src/a.ts"],
  counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
  testFileCounts: { current: 0, pending: 1, stale: 0, unknown: 0 },
  testFilesByPhase: { running: 0, queued: 1 },
  testFilesListed: true,
  refinedRevision: 1,
  daemon: { state: "alive", lastHeartbeatAt: T0 },
});

function baseWithEdit() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  raw.results.putMany([{ ...result(A, "pass", { revision: 0 }), durationMs: 1_000 }]);
  return { raw, sink };
}

function editA(raw: Store, at: number): number {
  const rev = raw.revisions.append({
    worktreeId: WT,
    createdAt: at,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "src/a.ts", oldHash: null, newHash: "h1" }],
  }).number;
  recordRefinedApplied(raw, WT, rev);
  raw.testFileKeys.upsertMany([
    { worktreeId: WT, testFile: FILE, key: "k2", revision: rev, pending: "queued" },
  ]);
  recordRekeyed(raw, WT, [{ id: FILE_ID, open: rev, moved: rev }], []);
  return rev;
}

describe("store trace: tool boundary own-edit lifecycle (row 005-131)", () => {
  it("after the session's own edit (first-edit line)", async () => {
    const { raw } = baseWithEdit();
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
      inTurn: true,
    });
    editA(raw, T0 + 100);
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
        meta.get commitReports | meta.get edits | revisions.latest | meta.get registered | revisions.range | meta.get refined
        testFileKeys.list | meta.get rekeyed | worktrees.get | meta.get editsLate | worktrees.get | meta.get daemonExit | meta.get notes
        meta.get daemonHandoffShort | meta.get feedDelivered | revisions.get | meta.get editTimings | results.newestForTestFile
        consumers.touch | knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get countsOwed | consumers.list | meta.get edits | meta.set edits | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: PENDING_HEADER,
      label: "transitions",
      entries: [],
      stillFailing: [],
      sawEdit: { queued: 1 },
      ownEdits: { files: 1, owed: 1 },
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      edits: { [SLOT]: { since: 0, said: true } },
      refined: 1,
      rekeyed: { [FILE_ID]: [1, 1] },
      revisionTold: { [SLOT]: 1 },
    });
  });

  it("after the session's own edit when late", async () => {
    const { raw } = baseWithEdit();
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
      inTurn: true,
    });
    editA(raw, T0 + 100);
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 1_000 }).onToolBoundary(C1);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, {
      status: fixedStatus(),
      now: tracedClock(T0 + 62_000, trace),
    });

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
        meta.get commitReports | meta.get edits | revisions.latest | meta.get registered | revisions.range | meta.get refined
        testFileKeys.list | meta.get rekeyed | worktrees.get | meta.get editsLate | worktrees.get | meta.get daemonExit | meta.get notes
        meta.get daemonHandoffShort | meta.get feedDelivered | revisions.get | meta.get editTimings | results.newestForTestFile
        meta.get editTimings | worktrees.get | meta.get yields
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.touch | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get countsOwed | consumers.list | meta.get editsLate | meta.set editsLate | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: PENDING_HEADER,
      label: "transitions",
      entries: [],
      stillFailing: [],
      ownEdits: { files: 1, owed: 1 },
      editsLate: {
        kind: "owed",
        revision: 1,
        owed: 1,
        files: 1,
        editRevision: 1,
        ageMs: 61_900,
        named: ["src/a.test.ts"],
      },
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      edits: { [SLOT]: { since: 0, said: true } },
      editsLate: { [SLOT]: 1 },
      refined: 1,
      rekeyed: { [FILE_ID]: [1, 1] },
      revisionTold: { [SLOT]: 1 },
    });
  });

  it("after late when caught up", async () => {
    const { raw, sink } = baseWithEdit();
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
      inTurn: true,
    });
    const rev = editA(raw, T0 + 100);
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 1_000 }).onToolBoundary(C1);
    await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 62_000 }).onToolBoundary(C1);
    raw.testFileKeys.upsertMany([
      { worktreeId: WT, testFile: FILE, key: "k2", revision: rev, pending: null },
    ]);
    sink.applyResults(WT, rev, [result(A, "pass", { key: "k2", revision: rev })], NONE);
    recordRekeyed(raw, WT, [{ id: FILE_ID, open: null, moved: null }], []);
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, {
      status: fixedStatus(),
      now: tracedClock(T0 + 63_000, trace),
    });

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
        meta.get commitReports | meta.get edits | revisions.latest | meta.get registered | revisions.range | meta.get refined
        testFileKeys.list | meta.get rekeyed | meta.get editsLate | worktrees.get | meta.get daemonExit | meta.get notes
        meta.get daemonHandoffShort | meta.get feedDelivered | consumers.touch
        knownStates.list | meta.get revisionTold | worktrees.get | runs.inFlight | testFileKeys.list | revisions.latest
        meta.get headMove | meta.get refined | meta.get awaitingInstall | checkpoints.lastCompletedFull | checkpoints.lastCompleted
        worktrees.get | meta.get optimizerOff | meta.get remoteSummary | revisions.range
        meta.get mergeHold | meta.get commandHold | meta.get daemonExit | meta.get notes | meta.get daemonHandoffShort | meta.get feedDelivered
        meta.get livenessTold | consumers.list | meta.get revisionTold | meta.set revisionTold
        meta.get countsOwed | consumers.list | meta.get editsLate | meta.set editsLate
        consumers.list | meta.get edits | meta.set edits | meta.get edits | meta.get registeredLeft
        meta.get rekeyed | meta.get rekeyed | meta.delete rekeyed | commit
      `),
    );
    expect(payload).toEqual({
      schemaVersion: 1,
      consumer: C1,
      header: emptyHeader({
        revision: 1,
        changedPaths: ["src/a.ts"],
        counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
        testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 },
        testFilesListed: true,
        refinedRevision: 1,
        daemon: { state: "alive", lastHeartbeatAt: T0 },
      }),
      label: "transitions",
      entries: [],
      stillFailing: [],
      ownEdits: { files: 1, owed: 0 },
      caughtUp: { revision: 1, files: 1, unknown: 0 },
    });
    expect(metaRows(raw, WT)).toEqual({
      ...BASE_ROWS,
      edits: { [SLOT]: { since: 1, said: true } },
      editsLate: {},
      refined: 1,
      revisionTold: { [SLOT]: 1 },
    });
  });
});
