import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { dropGoneHarnesses, dropLeft, expireConsumers } from "../../src/core/delivery/expiry.js";
import { markLeaving } from "../../src/core/delivery/leaving.js";
import { recordUncoveredTold } from "../../src/core/delivery/uncovered.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { addCommandHold } from "../../src/core/scheduler/hold-rows.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { checkIdentity } from "../../src/core/state/derive.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import {
  CONSUMER_EXPIRY_MS,
  LEAVING_GRACE_MS,
  WAITERLESS_EXPIRY_MS,
} from "../../src/core/types/store-records.js";
import { acquireWaiterLock } from "../../src/core/waiter-lock/waiter-lock.js";
import { check, FILE, freshStore, result, setKey, WT } from "../state/helpers.js";
import { tempDir } from "../store/helpers.js";
import { fixedStatus } from "./fakes.js";
import { calls, liveDaemonAt, metaRows, traced, tracedClock } from "./trace-store.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const SLOT = "s1\nmain";
const T0 = 10_000;
const LAST_SEEN = T0 + 62_200;
const NONE = { checkpointId: null };
const A = check("a");
const A_ID = checkIdentity(A);
const FILE_ID = testFileId(FILE);
const HARNESS = { pid: 4242, pidNamespace: "ns-1", startTime: 100 };
const HOLD = {
  token: "h1",
  since: T0 + 62_100,
  until: T0 + 200_000,
  command: "pnpm build",
  wrapper: null,
  child: null,
};

const PARK_AND_FORGET_TRACE = `
  meta.get edits | meta.get uncoveredTold | meta.get registered | meta.get registered
  consumers.list | meta.get registered | meta.set registered | revisions.latest
  meta.get registeredLeft | meta.set registeredLeft | consumers.unregister
  consumers.list | meta.get livenessTold | meta.set livenessTold
  consumers.list | meta.get revisionTold | meta.set revisionTold
  consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold | meta.get commitTold
  consumers.list | meta.get countsOwed
  consumers.list | meta.get holdTold | meta.set holdTold
  consumers.list | meta.get turn | meta.set turn
  consumers.list | meta.get harnessProcess | meta.set harnessProcess
  consumers.list | meta.get consumerVersion | meta.set consumerVersion
  consumers.list | meta.get edits | meta.set edits
  consumers.list | meta.get editsLate | meta.set editsLate
  meta.get edits | meta.get registeredLeft | meta.get rekeyed
  meta.get uncoveredTold | consumers.list | meta.get uncoveredTold | meta.set uncoveredTold
  meta.get registrationOwed | consumers.list | meta.get registrationOwed | meta.set registrationOwed
  consumers.list | meta.get stopWait
  meta.get leaving | consumers.list | meta.get leaving | meta.set leaving
  meta.get viewMark | consumers.list | meta.get viewMark | meta.set viewMark
  meta.get testCommandDenied
  meta.set departed | commit
`;

function droppedRows(at: number) {
  return {
    commandHold: { v: 1, entries: [HOLD] },
    consumerVersion: {},
    daemonBootstrapped: 1,
    daemonToken: { startedAt: 1, squealVersion: "0.0.0-test", token: "live" },
    departed: at,
    edits: {},
    editsLate: {},
    failureKeys: { [A_ID]: "k1" },
    failureProducers: { [A_ID]: { runId: "run-1", recordedAt: 1_000 } },
    harnessProcess: {},
    holdTold: {},
    leaving: {},
    livenessTold: {},
    refined: 1,
    registered: {},
    registeredKeys: { snapshots: [{ [FILE_ID]: "k1" }], slots: { [SLOT]: 0 } },
    registeredLeft: {
      [SLOT]: {
        since: 0,
        gaps: [],
        scanned: 1,
        leftAt: 1,
        leftTime: at,
        said: true,
        uncovered: ["src/untested.ts"],
        editsSince: 0,
      },
    },
    registrationOwed: {},
    rekeyed: { [FILE_ID]: [1, 1] },
    revisionTold: {},
    turn: {},
    uncoveredTold: {},
    viewMark: {},
  };
}

/** Populates a failure, told hold, edit + late mark, uncovered path, harness, version and leaving mark. */
async function richSession() {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  raw.results.putMany([{ ...result(A, "pass", { revision: 0 }), durationMs: 1_000 }]);
  await createDelivery(raw, {
    status: fixedStatus(),
    now: () => T0,
    harnessProcess: () => HARNESS,
    squealVersion: "0.1.706",
  }).register(C1, { atStart: true, inTurn: true, owesText: { primer: true } });
  sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE);
  await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 200 }).onToolBoundary(C1);
  const rev = raw.revisions.append({
    worktreeId: WT,
    createdAt: T0 + 300,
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
  await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 400 }).onToolBoundary(C1);
  await createDelivery(raw, { status: fixedStatus(), now: () => T0 + 62_000 }).onToolBoundary(C1);
  addCommandHold(raw, WT, HOLD);
  await createDelivery(raw, { status: fixedStatus(), now: () => LAST_SEEN }).onToolBoundary(C1);
  raw.transaction(() => {
    recordUncoveredTold(raw, C1, ["src/untested.ts"]);
    markLeaving(raw, C1, T0 + 62_500);
  });
  return raw;
}

describe("store trace: session end (row 005-131)", () => {
  it("unregister", async () => {
    const raw = await richSession();
    const at = T0 + 63_000;
    const { store, trace, watchClock } = traced(raw);
    const d = createDelivery(store, { status: fixedStatus(), now: tracedClock(at, trace) });

    const stop = watchClock();
    let payload: Awaited<ReturnType<typeof d.unregister>>;
    try {
      payload = await d.unregister(C1);
    } finally {
      stop();
    }

    expect(trace).toEqual(calls(`begin | now | ${PARK_AND_FORGET_TRACE}`));
    expect(payload).toBeUndefined();
    expect(metaRows(raw, WT)).toEqual(droppedRows(at));
  });

  it("expireConsumers for a consumer 12 hours silent", async () => {
    const raw = await richSession();
    const at = LAST_SEEN + CONSUMER_EXPIRY_MS + 1;
    const { store, trace, watchClock } = traced(raw);

    const stop = watchClock();
    let payload: ReturnType<typeof expireConsumers>;
    try {
      payload = expireConsumers(store, at);
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.expire
        consumers.list | meta.get livenessTold | meta.set livenessTold
        consumers.list | meta.get revisionTold | meta.set revisionTold
        consumers.list | meta.get slowTierTold | consumers.list | meta.get groupTiersTold | meta.get commitTold
        consumers.list | meta.get countsOwed
        consumers.list | meta.get holdTold | meta.set holdTold
        consumers.list | meta.get turn | meta.set turn
        consumers.list | meta.get harnessProcess | meta.set harnessProcess
        consumers.list | meta.get consumerVersion | meta.set consumerVersion
        consumers.list | meta.get edits | meta.set edits
        consumers.list | meta.get editsLate | meta.set editsLate
        meta.get edits | meta.get registeredLeft | meta.get rekeyed
        meta.get uncoveredTold | consumers.list | meta.get uncoveredTold | meta.set uncoveredTold
        meta.get registrationOwed | consumers.list | meta.get registrationOwed | meta.set registrationOwed
        consumers.list | meta.get stopWait
        meta.get leaving | consumers.list | meta.get leaving | meta.set leaving
        meta.get viewMark | consumers.list | meta.get viewMark | meta.set viewMark
        meta.get registeredKeys | meta.set registeredKeys
        meta.get testCommandDenied
        meta.set departed | commit
      `),
    );
    expect(payload).toEqual([C1]);
    const { registeredLeft: _omitted, ...withoutPark } = droppedRows(at);
    expect(metaRows(raw, WT)).toEqual({
      ...withoutPark,
      registered: { [SLOT]: { since: 0, gaps: [], scanned: 1 } },
      registeredKeys: { snapshots: [], slots: {} },
    });
  });

  it("expireConsumers for a waiterless consumer with locksDir", async () => {
    const raw = await richSession();
    const locksDir = tempDir("squeal-trace-locks-");
    acquireWaiterLock(locksDir, C1)?.release(false);
    const at = LAST_SEEN + WAITERLESS_EXPIRY_MS + 1;
    const { store, trace, watchClock } = traced(raw);

    const stop = watchClock();
    let payload: ReturnType<typeof expireConsumers>;
    try {
      payload = expireConsumers(store, at, { locksDir });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        begin | consumers.expire | commit | consumers.idleSince
        begin | consumers.get | ${PARK_AND_FORGET_TRACE}
      `),
    );
    expect(payload).toEqual([C1]);
    expect(metaRows(raw, WT)).toEqual(droppedRows(at));
  });

  it("dropGoneHarnesses", async () => {
    const raw = await richSession();
    const locksDir = tempDir("squeal-trace-locks-");
    const at = T0 + 63_000;
    const { store, trace, watchClock } = traced(raw);

    const stop = watchClock();
    let payload: ReturnType<typeof dropGoneHarnesses>;
    try {
      payload = dropGoneHarnesses(store, WT, at, { locksDir, isGone: () => true });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        meta.get harnessProcess | consumers.list
        begin | consumers.get | meta.get harnessProcess | ${PARK_AND_FORGET_TRACE}
      `),
    );
    expect(payload).toEqual([C1]);
    expect(metaRows(raw, WT)).toEqual(droppedRows(at));
  });

  it("dropLeft", async () => {
    const raw = await richSession();
    const locksDir = tempDir("squeal-trace-locks-");
    const at = T0 + 62_500 + LEAVING_GRACE_MS + 1;
    const { store, trace, watchClock } = traced(raw);

    const stop = watchClock();
    let payload: ReturnType<typeof dropLeft>;
    try {
      payload = dropLeft(store, WT, at, { locksDir });
    } finally {
      stop();
    }

    expect(trace).toEqual(
      calls(`
        consumers.list | meta.get leaving
        begin | consumers.get | meta.get leaving | ${PARK_AND_FORGET_TRACE}
      `),
    );
    expect(payload).toEqual([C1]);
    expect(metaRows(raw, WT)).toEqual(droppedRows(at));
  });
});
