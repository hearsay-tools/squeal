import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { expireConsumers } from "../../src/core/delivery/expiry.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { FEED_LATE_MS } from "../../src/core/status/feed-late.js";
import { ensureBirthMarks } from "../../src/core/store/state-born.js";
import type { Consumer, HarnessDelivery } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { PolicyFile } from "../../src/core/types/policy.js";
import { type Store, type WorktreeMetaRow, worktreeMetaKey } from "../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS, type HarnessProcess } from "../../src/core/types/store-records.js";
import { CLAUDE_CODE_TRAITS } from "../../src/harness/claude-code/traits.js";
import { type HookDeps, withContext } from "../../src/harness/shared/hook.js";
import { stopSlow } from "../../src/harness/shared/stop-slow.js";
import { uncoveredEditLine } from "../../src/harness/shared/uncovered-edit.js";
import { CODE_OFF } from "../helpers/policy.js";
import { check, result, setKey } from "../state/helpers.js";
import { fakeRepo, seedStore } from "../status/helpers.js";
import { fixedStatus } from "./fakes.js";

/*
 * Row 005-140 (`docs/specifications/005-agent-adoption/tasks/wave-35.md`), phase 3:
 * second registration while still registered, unregister (parking registeredLeft),
 * registration taking up the parked registration, and 12-hour expiry of the other session.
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

const T0 = 3_000_000;
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const SLOW: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const UNIT = check("unit", FAST);
const E2E = check("e2e", SLOW);
const H1: HarnessProcess = { pid: 101, startTime: 10, pidNamespace: "ns1" };
const H2: HarnessProcess = { pid: 202, startTime: 20, pidNamespace: "ns1" };
const METHOD = "static imports plus declared inputs" as const;

const POLICY: PolicyFile = {
  ...CODE_OFF,
  checks: [{ name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" }],
  stop: { waitMs: 0, maxHolds: 1 },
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

describe("stored bytes of the 21 per-session meta rows, phase 3 (row 005-140)", () => {
  it("pins raw JSON text across still-registered re-register, unregister, parked resume and 12h expiry", async () => {
    const repo = fakeRepo();
    const store = seedStore(repo);
    ensureBirthMarks(store);
    const worktreeId = repo.mainId;
    const location = { root: repo.main, commonDir: repo.commonDir };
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
    let version = "0.1.705";
    const setDaemon = () =>
      store.worktrees.setDaemon(worktreeId, {
        socketPath: `/tmp/squeal-005-140-e-${worktreeId}.sock`,
        startedAt: 1,
        heartbeatAt: now,
        heartbeatIntervalMs: 3_600_000,
        squealVersion: "0.0.0-test",
        token: "live",
      });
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
    const delivery = (harness: HarnessProcess = H1, ver = version): HarnessDelivery =>
      createDelivery(store, {
        status: fixedStatus(),
        now: () => now,
        harnessProcess: () => harness,
        squealVersion: ver,
      });
    const hookDeps = (): HookDeps => ({
      harness: CLAUDE_CODE_TRAITS,
      env: {},
      ensureDaemon: async () => "alive",
      now: () => now,
      harnessProcess: () => H1,
      squealVersion: version,
      pollIntervalMs: 10,
    });

    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(POLICY));
    mkdirSync(join(repo.main, "src"), { recursive: true });
    writeFileSync(join(repo.main, "src/orphan.ts"), "export const orphan = 1;\n");
    setDaemon();
    const r1 = rev("src/x.ts");
    setKey(store, "u1", { file: FAST, worktreeId });
    setKey(store, "s1", { file: SLOW, worktreeId });
    store.testFiles.put({
      testFile: FAST,
      closure: { testFile: FAST, paths: ["src/a.ts"], complete: true, method: METHOD },
      updatedAt: T0,
      updatedBy: worktreeId,
    });
    store.testFiles.put({
      testFile: SLOW,
      closure: { testFile: SLOW, paths: [], complete: true, method: METHOD },
      updatedAt: T0,
      updatedBy: worktreeId,
    });
    const res1 = [
      result(UNIT, "pass", { key: "u1", worktreeId, revision: r1 }),
      result(E2E, "pass", { key: "s1", worktreeId, revision: r1 }),
    ];
    store.results.putMany(res1);
    sink.applyResults(worktreeId, r1, res1, { checkpointId: null });
    await delivery().register(C1, { atStart: true, inTurn: true });
    now += 100;
    const c2LastSeen = now;
    await delivery(H2, "0.1.706").register(C2, { atStart: true, inTurn: true });

    // Seed uncoveredTold, stopWait, and editsLate through public paths before phase 3 begins.
    now += 100;
    rev("src/orphan.ts");
    await withContext({ session_id: "s1" }, location, hookDeps(), (ctx) =>
      ctx.write(() => uncoveredEditLine(ctx)),
    );
    await delivery().endTurn(C1, { handoff: true });
    await stopSlow({ session_id: "s1" }, location, hookDeps());
    now += 100;
    const r3 = rev("src/a.ts");
    setKey(store, "u2", { file: FAST, worktreeId, pending: "queued" });
    recordRekeyed(store, worktreeId, [{ id: testFileId(FAST), open: r3, moved: r3 }], []);
    now += FEED_LATE_MS + 60_000;
    setDaemon();
    expect((await delivery().onToolBoundary(C1))?.editsLate?.kind).toBe("owed");

    const seen = new Set<WorktreeMetaRow>();
    let prev = snapshot(store, worktreeId);
    const step = (expected: Partial<Record<WorktreeMetaRow, string | null>>) => {
      const next = snapshot(store, worktreeId);
      const changed = diff(prev, next);
      prev = next;
      expect(changed).toEqual(expected);
      for (const row of Object.keys(expected) as WorktreeMetaRow[]) seen.add(row);
    };

    // 17. Second registration while still registered (ends editsLate on new failure, clears stopWait).
    now += 100;
    setKey(store, "u2", { file: FAST, worktreeId, pending: null });
    const e2eFail = [result(E2E, "fail", { key: "s1", worktreeId, revision: r3 })];
    store.results.putMany(e2eFail);
    sink.applyResults(worktreeId, r3, e2eFail, { checkpointId: null });
    version = "0.1.707";
    await delivery(H1, version).register(C1, { atStart: true, inTurn: true });
    step({
      consumerVersion: '{"s1\\nmain":"0.1.707","s2\\nmain":"0.1.706"}',
      editsLate: '{"s1\\nmain":{"ended":3}}',
      stopWait: "{}",
      viewMark: '{"s1\\nmain":{"mark":2,"at":3120400},"s2\\nmain":{"mark":2,"at":3000100}}',
    });

    // 18. Unregister C1 (parks registeredLeft, clears C1's active slots).
    now += 100;
    await delivery(H1, version).unregister(C1);
    step({
      consumerVersion: '{"s2\\nmain":"0.1.706"}',
      edits: '{"s2\\nmain":{"since":1,"said":false}}',
      editsLate: "{}",
      groupTiersTold: '{"s2\\nmain":"[[\\"e2e\\",\\"current\\"]]"}',
      harnessProcess: '{"s2\\nmain":{"pid":202,"startTime":20,"pidNamespace":"ns1"}}',
      livenessTold: '{"s2\\nmain":{"state":"validating","notes":[]}}',
      registered: '{"s2\\nmain":1}',
      registeredLeft:
        '{"s1\\nmain":{"since":1,"gaps":[],"leftAt":3,"leftTime":3120500,"said":true,"uncovered":["src/orphan.ts"],"editsSince":1}}',
      revisionTold: '{"s2\\nmain":1}',
      turn: '{"s2\\nmain":{"turn":"in-turn"}}',
      uncoveredTold: "{}",
      viewMark: '{"s2\\nmain":{"mark":2,"at":3000100}}',
    });

    // 19. Registration that takes up parked registration after a revision gap.
    now = c2LastSeen + CONSUMER_EXPIRY_MS - 1_000;
    setDaemon();
    rev("src/gap.ts");
    await delivery(H1, version).register(C1, { atStart: true, inTurn: true });
    step({
      consumerVersion: '{"s2\\nmain":"0.1.706","s1\\nmain":"0.1.707"}',
      edits: '{"s2\\nmain":{"since":1,"said":false},"s1\\nmain":{"since":1,"said":true}}',
      groupTiersTold:
        '{"s2\\nmain":"[[\\"e2e\\",\\"current\\"]]","s1\\nmain":"[[\\"e2e\\",\\"current\\"]]"}',
      harnessProcess:
        '{"s2\\nmain":{"pid":202,"startTime":20,"pidNamespace":"ns1"},"s1\\nmain":{"pid":101,"startTime":10,"pidNamespace":"ns1"}}',
      livenessTold:
        '{"s2\\nmain":{"state":"validating","notes":[]},"s1\\nmain":{"state":"validating","notes":[]}}',
      registered: '{"s2\\nmain":1,"s1\\nmain":{"since":1,"gaps":[[3,4]]}}',
      registeredLeft: "{}",
      revisionTold: '{"s2\\nmain":1,"s1\\nmain":4}',
      turn: '{"s2\\nmain":{"turn":"in-turn"},"s1\\nmain":{"turn":"in-turn"}}',
      uncoveredTold: '{"s1\\nmain":["src/orphan.ts"]}',
      viewMark: '{"s2\\nmain":{"mark":2,"at":3000100},"s1\\nmain":{"mark":2,"at":46199100}}',
    });

    // 20. 12-hour expiry of the other session (C2 expires while C1 stays).
    now = c2LastSeen + CONSUMER_EXPIRY_MS + 1;
    setDaemon();
    expect(expireConsumers(store, now)).toEqual([C2]);
    step({
      consumerVersion: '{"s1\\nmain":"0.1.707"}',
      edits: '{"s1\\nmain":{"since":1,"said":true}}',
      groupTiersTold: '{"s1\\nmain":"[[\\"e2e\\",\\"current\\"]]"}',
      harnessProcess: '{"s1\\nmain":{"pid":101,"startTime":10,"pidNamespace":"ns1"}}',
      livenessTold: '{"s1\\nmain":{"state":"validating","notes":[]}}',
      registeredKeys:
        '{"snapshots":[{"\\u0000src/a.test.ts":"u1","\\u0000test/e2e/a.test.ts":"s1"}],"slots":{"s1\\nmain":0}}',
      revisionTold: '{"s1\\nmain":4}',
      turn: '{"s1\\nmain":{"turn":"in-turn"}}',
      viewMark: '{"s1\\nmain":{"mark":2,"at":46199100}}',
    });

    expect([...seen].sort()).toEqual([
      "consumerVersion",
      "edits",
      "editsLate",
      "groupTiersTold",
      "harnessProcess",
      "livenessTold",
      "registered",
      "registeredKeys",
      "registeredLeft",
      "revisionTold",
      "stopWait",
      "turn",
      "uncoveredTold",
      "viewMark",
    ]);
  });
});
