import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { writeCommitReports } from "../../src/core/commit/store.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { mergeHoldMetaKey } from "../../src/core/scheduler/hold-rows.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { FEED_LATE_MS } from "../../src/core/status/feed-late.js";
import { ensureBirthMarks } from "../../src/core/store/state-born.js";
import type { Consumer, HarnessDelivery } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { PolicyFile } from "../../src/core/types/policy.js";
import { type Store, type WorktreeMetaRow, worktreeMetaKey } from "../../src/core/types/store.js";
import type { HarnessProcess } from "../../src/core/types/store-records.js";
import { CODE_OFF } from "../helpers/policy.js";
import { check, result, setKey } from "../state/helpers.js";
import { fakeRepo, seedStore } from "../status/helpers.js";
import { fixedStatus } from "./fakes.js";

/*
 * Row 005-140 (`docs/specifications/005-agent-adoption/tasks/wave-35.md`):
 * pins the exact raw JSON bytes stored in every one of the 21 per-session meta
 * rows across one scripted two-session life through public paths.
 */

const SESSION_ROWS: readonly WorktreeMetaRow[] = [
  "livenessTold",
  "revisionTold",
  "slowTierTold",
  "groupTiersTold",
  "commitTold",
  "countsOwed",
  "holdTold",
  "edits",
  "editsLate",
  "viewMark",
  "turn",
  "leaving",
  "uncoveredTold",
  "testCommandDenied",
  "stopWait",
  "registrationOwed",
  "harnessProcess",
  "consumerVersion",
  "registered",
  "registeredLeft",
  "registeredKeys",
];

const T0 = 1_000_000;
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const SLOW: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const UNIT = check("unit", FAST);
const E2E = check("e2e", SLOW);
const H1: HarnessProcess = { pid: 101, startTime: 10, pidNamespace: "ns1" };
const H2: HarnessProcess = { pid: 202, startTime: 20, pidNamespace: "ns1" };
const MERGE_HOLD = JSON.stringify({ v: 1, since: 1, revision: 1, paths: ["a.ts"], count: 1 });

const SLOW_POLICY: PolicyFile = {
  ...CODE_OFF,
  slow: { include: ["test/e2e/**"] },
  testCommand: { denyWhenCurrent: true },
};

const GROUPS_POLICY: PolicyFile = {
  ...CODE_OFF,
  checks: [
    { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
    { name: "ci", runner: "vitest", tests: ["test/**"], at: "commit" },
  ],
  stop: { waitMs: 0 },
  testCommand: { denyWhenCurrent: true },
};

function snapshot(store: Store, worktreeId: string): Record<WorktreeMetaRow, string | null> {
  const out = {} as Record<WorktreeMetaRow, string | null>;
  for (const row of SESSION_ROWS) out[row] = store.meta.get(worktreeMetaKey(row, worktreeId));
  return out;
}

function diff(
  before: Record<WorktreeMetaRow, string | null>,
  after: Record<WorktreeMetaRow, string | null>,
): Partial<Record<WorktreeMetaRow, string | null>> {
  const changed: Partial<Record<WorktreeMetaRow, string | null>> = {};
  for (const row of SESSION_ROWS) {
    if (after[row] !== before[row]) changed[row] = after[row];
  }
  return changed;
}

describe("stored bytes of the 21 per-session meta rows (row 005-140)", () => {
  it("pins exact raw JSON text for every changed per-session row across a two-session life", async () => {
    const repo = fakeRepo();
    const store = seedStore(repo);
    ensureBirthMarks(store);
    const worktreeId = repo.mainId;
    const C1: Consumer = { worktreeId, sessionId: "s1", agentId: "main" };
    const C2: Consumer = { worktreeId, sessionId: "s2", agentId: "main" };

    store.worktrees.upsert({
      id: worktreeId,
      root: repo.main,
      commonDir: repo.commonDir,
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    const sink = createStateSink(store);
    let now = T0;
    const setPolicy = (policy: PolicyFile) =>
      writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(policy));
    const setDaemon = (alive: boolean) => {
      store.worktrees.setDaemon(
        worktreeId,
        alive
          ? {
              socketPath: `/tmp/squeal-005-140-${worktreeId}.sock`,
              startedAt: 1,
              heartbeatAt: now,
              heartbeatIntervalMs: 3_600_000,
              squealVersion: "0.0.0-test",
              token: "live",
            }
          : null,
      );
    };
    const rev = (path: string) => {
      const n = store.revisions.append({
        worktreeId,
        createdAt: now,
        head: null,
        dirty: true,
        trigger: "watch",
        changes: [{ path, oldHash: null, newHash: `h${now}-${path}` }],
      }).number;
      recordRefinedApplied(store, worktreeId, n);
      return n;
    };
    const delivery = (harness: HarnessProcess = H1, squealVersion = "0.1.705"): HarnessDelivery =>
      createDelivery(store, {
        status: fixedStatus(),
        now: () => now,
        harnessProcess: () => harness,
        squealVersion,
      });

    setPolicy(SLOW_POLICY);
    setDaemon(true);
    const r1 = rev("src/x.ts");
    setKey(store, "u1", { file: FAST, worktreeId });
    setKey(store, "s1", { file: SLOW, worktreeId });
    const res1 = [
      result(UNIT, "pass", { key: "u1", worktreeId, revision: r1 }),
      result(E2E, "pass", { key: "s1", worktreeId, revision: r1 }),
    ];
    store.results.putMany(res1);
    sink.applyResults(worktreeId, r1, res1, { checkpointId: null });

    const seen = new Set<WorktreeMetaRow>();
    let prev = snapshot(store, worktreeId);
    const step = (expected: Partial<Record<WorktreeMetaRow, string | null>>) => {
      const next = snapshot(store, worktreeId);
      const changed = diff(prev, next);
      prev = next;
      expect(changed).toEqual(expected);
      for (const row of Object.keys(expected) as WorktreeMetaRow[]) seen.add(row);
    };

    // 1. Registration of a session not registered before, with a live daemon that listed test files.
    await delivery().register(C1, { atStart: true, inTurn: true, owesText: { primer: true } });
    step({
      consumerVersion: '{"s1\\nmain":"0.1.705"}',
      edits: '{"s1\\nmain":{"since":1,"said":false}}',
      harnessProcess: '{"s1\\nmain":{"pid":101,"startTime":10,"pidNamespace":"ns1"}}',
      livenessTold: '{"s1\\nmain":{"state":"validating","notes":[]}}',
      registered: '{"s1\\nmain":1}',
      registeredKeys:
        '{"snapshots":[{"\\u0000src/a.test.ts":"u1","\\u0000test/e2e/a.test.ts":"s1"}],"slots":{"s1\\nmain":0}}',
      registrationOwed: '{"s1\\nmain":{"primer":true}}',
      revisionTold: '{"s1\\nmain":1}',
      slowTierTold: '{"s1\\nmain":"[1,1,0,0,1,null]"}',
      turn: '{"s1\\nmain":{"turn":"in-turn"}}',
      viewMark: '{"s1\\nmain":{"mark":2,"at":1000000}}',
    });

    // 2. Registration text handed over.
    await delivery().registrationSent(C1);
    step({ registrationOwed: "{}" });

    // 3. Second session's registration.
    now += 100;
    await delivery(H2, "0.1.706").register(C2, { atStart: true, inTurn: true });
    step({
      consumerVersion: '{"s1\\nmain":"0.1.705","s2\\nmain":"0.1.706"}',
      edits: '{"s1\\nmain":{"since":1,"said":false},"s2\\nmain":{"since":1,"said":false}}',
      harnessProcess:
        '{"s1\\nmain":{"pid":101,"startTime":10,"pidNamespace":"ns1"},"s2\\nmain":{"pid":202,"startTime":20,"pidNamespace":"ns1"}}',
      livenessTold:
        '{"s1\\nmain":{"state":"validating","notes":[]},"s2\\nmain":{"state":"validating","notes":[]}}',
      registered: '{"s1\\nmain":1,"s2\\nmain":1}',
      registeredKeys:
        '{"snapshots":[{"\\u0000src/a.test.ts":"u1","\\u0000test/e2e/a.test.ts":"s1"}],"slots":{"s1\\nmain":0,"s2\\nmain":0}}',
      revisionTold: '{"s1\\nmain":1,"s2\\nmain":1}',
      slowTierTold: '{"s1\\nmain":"[1,1,0,0,1,null]","s2\\nmain":"[1,1,0,0,1,null]"}',
      turn: '{"s1\\nmain":{"turn":"in-turn"},"s2\\nmain":{"turn":"in-turn"}}',
      viewMark: '{"s1\\nmain":{"mark":2,"at":1000000},"s2\\nmain":{"mark":2,"at":1000100}}',
    });

    // 4. Tool boundary with a new failure.
    now += 100;
    const r2 = rev("src/a.ts");
    const failRes = [result(UNIT, "fail", { key: "u1", worktreeId, revision: r2 })];
    store.results.putMany(failRes);
    sink.applyResults(worktreeId, r2, failRes, { checkpointId: null });
    expect((await delivery().onToolBoundary(C1))?.entries.map((e) => e.kind)).toEqual([
      "pass-to-fail",
    ]);
    step({ revisionTold: '{"s1\\nmain":2,"s2\\nmain":1}' });

    // 5. Session's own edit and first-edit line.
    now += 100;
    const r3 = rev("src/a.ts");
    setKey(store, "u2", { file: FAST, worktreeId, revision: r3, pending: "queued" });
    recordRekeyed(store, worktreeId, [{ id: testFileId(FAST), open: r3, moved: r3 }], []);
    expect((await delivery().onToolBoundary(C1))?.sawEdit).toEqual({ queued: 1 });
    step({
      edits: '{"s1\\nmain":{"since":1,"said":true},"s2\\nmain":{"since":1,"said":false}}',
      revisionTold: '{"s1\\nmain":3,"s2\\nmain":1}',
    });

    // 6. Late notice.
    now += FEED_LATE_MS + 60_000;
    setDaemon(true);
    expect((await delivery().onToolBoundary(C1))?.editsLate?.kind).toBe("owed");
    step({ editsLate: '{"s1\\nmain":3}' });

    // 7. Caught up after late notice.
    now += 100;
    setKey(store, "u2", { file: FAST, worktreeId, revision: r3, pending: null });
    recordRekeyed(store, worktreeId, [{ id: testFileId(FAST), open: null, moved: null }], []);
    const passRes = [result(UNIT, "pass", { key: "u2", worktreeId, revision: r3 })];
    store.results.putMany(passRes);
    sink.applyResults(worktreeId, r3, passRes, { checkpointId: null });
    expect((await delivery().onToolBoundary(C1))?.caughtUp).toBeDefined();
    step({
      edits: '{"s1\\nmain":{"since":3,"said":true},"s2\\nmain":{"since":1,"said":false}}',
      editsLate: "{}",
    });

    // 8a. Hold starts.
    now += 100;
    store.meta.set(mergeHoldMetaKey(worktreeId), MERGE_HOLD);
    expect((await delivery().onToolBoundary(C1))?.holds).toBeDefined();
    step({ holdTold: '{"s1\\nmain":[{"id":"merge","ended":{"cause":"merge"}}]}' });

    // 8b. Hold ends.
    now += 100;
    store.meta.delete(mergeHoldMetaKey(worktreeId));
    expect((await delivery().onToolBoundary(C1))?.holds).toBeDefined();
    step({ holdTold: "{}" });

    // 9. Commit report told (and group tiers with checks policy).
    now += 100;
    setPolicy(GROUPS_POLICY);
    writeCommitReports(store.meta, worktreeId, "aaa1111", {
      commit: "aaa1111",
      revision: r3,
      at: now,
      tests: { files: 1, failures: 0, notDetermined: 0, running: 0, unknown: 0 },
    });
    expect((await delivery().onToolBoundary(C1))?.commitChanged).toBe(true);
    step({
      commitTold: '{"s1\\nmain":"aaa1111"}',
      groupTiersTold: '{"s1\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]"}',
    });

    // 10a. Second session registers while test files are unlisted (owes counts).
    now += 100;
    store.testFileKeys.remove(worktreeId, [FAST, SLOW]);
    await delivery(H2, "0.1.706").register(C2, { atStart: true, inTurn: true });
    step({
      commitTold: '{"s1\\nmain":"aaa1111","s2\\nmain":"aaa1111"}',
      countsOwed: '{"s2\\nmain":true}',
      groupTiersTold:
        '{"s1\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]","s2\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]"}',
      revisionTold: '{"s1\\nmain":3,"s2\\nmain":3}',
      slowTierTold: '{"s1\\nmain":"[1,1,0,0,1,null]"}',
      viewMark: '{"s1\\nmain":{"mark":2,"at":1000000},"s2\\nmain":{"mark":2,"at":1120800}}',
    });

    // 10b. Test files listed again; owed counts paid.
    now += 100;
    setKey(store, "u2", { file: FAST, worktreeId, revision: r3, pending: null });
    setKey(store, "s1", { file: SLOW, worktreeId, revision: r1, pending: null });
    expect((await delivery(H2, "0.1.706").onToolBoundary(C2))?.countsOwed).toBeDefined();
    step({
      countsOwed: "{}",
      edits: '{"s1\\nmain":{"since":3,"said":true},"s2\\nmain":{"since":1,"said":true}}',
    });

    expect(seen.size).toBe(16);
  });
});
