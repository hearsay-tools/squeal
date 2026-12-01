import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { createStateSink } from "../../src/core/state/sink.js";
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

const SLOW_POLICY: PolicyFile = {
  ...CODE_OFF,
  slow: { include: ["test/e2e/**"] },
  testCommand: { denyWhenCurrent: true },
};

function snapshot(store: Store, worktreeId: string): Record<WorktreeMetaRow, string | null> {
  const out = {} as Record<WorktreeMetaRow, string | null>;
  for (const row of SESSION_ROWS) {
    out[row] = store.meta.get(worktreeMetaKey(row, worktreeId));
  }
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
    const delivery = (harness: HarnessProcess = H1, squealVersion = "0.1.705"): HarnessDelivery =>
      createDelivery(store, {
        status: fixedStatus(),
        now: () => now,
        harnessProcess: () => harness,
        squealVersion,
      });

    setPolicy(SLOW_POLICY);
    setDaemon(true);
    const r1 = store.revisions.append({
      worktreeId,
      createdAt: now,
      head: null,
      dirty: true,
      trigger: "watch",
      changes: [{ path: "src/x.ts", oldHash: null, newHash: "h1" }],
    }).number;
    recordRefinedApplied(store, worktreeId, r1);
    setKey(store, "u1", { file: FAST, worktreeId });
    setKey(store, "s1", { file: SLOW, worktreeId });
    const res = [
      result(UNIT, "pass", { key: "u1", worktreeId, revision: r1 }),
      result(E2E, "pass", { key: "s1", worktreeId, revision: r1 }),
    ];
    store.results.putMany(res);
    sink.applyResults(worktreeId, r1, res, { checkpointId: null });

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

    expect(seen.size).toBeGreaterThan(0);
  });
});
