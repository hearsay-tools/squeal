import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { writeCommitReports } from "../../src/core/commit/store.js";
import { readPolicy } from "../../src/core/daemon/policy.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { markLeaving } from "../../src/core/delivery/leaving.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { ensureBirthMarks } from "../../src/core/store/state-born.js";
import type { Consumer, HarnessDelivery } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { PolicyFile } from "../../src/core/types/policy.js";
import { type Store, type WorktreeMetaRow, worktreeMetaKey } from "../../src/core/types/store.js";
import type { HarnessProcess, ResultRecord } from "../../src/core/types/store-records.js";
import { CLAUDE_CODE_TRAITS } from "../../src/harness/claude-code/traits.js";
import { denyCurrentTestCommand, testCommandOf } from "../../src/harness/shared/deny.js";
import { type HookDeps, withContext } from "../../src/harness/shared/hook.js";
import { submitPrompt } from "../../src/harness/shared/prompt.js";
import { stopTurn } from "../../src/harness/shared/stop.js";
import { stopSlow } from "../../src/harness/shared/stop-slow.js";
import { uncoveredEditLine } from "../../src/harness/shared/uncovered-edit.js";
import { CODE_OFF } from "../helpers/policy.js";
import { check, result, setKey } from "../state/helpers.js";
import { fakeRepo, seedStore } from "../status/helpers.js";
import { fixedStatus } from "./fakes.js";

/*
 * Row 005-140 (`docs/specifications/005-agent-adoption/tasks/wave-35.md`), phase 2:
 * commit report, group tiers, owed counts paid, uncovered path, test-command deny,
 * Stop hold, leaving mark, prompt, endTurn with handoff, stopSlow, waiter delivery.
 */

const SESSION_ROWS = (
  "livenessTold revisionTold slowTierTold groupTiersTold commitTold countsOwed holdTold " +
  "edits editsLate viewMark turn leaving uncoveredTold testCommandDenied stopWait " +
  "registrationOwed harnessProcess consumerVersion registered registeredLeft registeredKeys"
).split(" ") as WorktreeMetaRow[];

const T0 = 2_000_000;
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const SLOW: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const UNIT = check("unit", FAST);
const E2E = check("e2e", SLOW);
const H1: HarnessProcess = { pid: 101, startTime: 10, pidNamespace: "ns1" };
const H2: HarnessProcess = { pid: 202, startTime: 20, pidNamespace: "ns1" };
const METHOD = "static imports plus declared inputs" as const;

const POLICY: PolicyFile = {
  ...CODE_OFF,
  checks: [
    { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
    { name: "ci", runner: "vitest", tests: ["test/**"], at: "commit" },
  ],
  stop: { waitMs: 0, maxHolds: 1 },
  testCommand: { denyWhenCurrent: true },
};

function snapshot(store: Store, worktreeId: string): Record<WorktreeMetaRow, string | null> {
  const out = {} as Record<WorktreeMetaRow, string | null>;
  for (const row of SESSION_ROWS) out[row] = store.meta.get(worktreeMetaKey(row, worktreeId));
  return out;
}

describe("stored bytes of the 21 per-session meta rows, phase 2 (row 005-140)", () => {
  it("pins raw JSON text across commit, owed counts, uncovered, deny, Stop hold, prompt, handoff and waiter", async () => {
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
    store.worktrees.setDaemon(worktreeId, {
      socketPath: `/tmp/squeal-005-140-h-${worktreeId}.sock`,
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
    const apply = (revision: number, records: readonly ResultRecord[]) => {
      store.results.putMany(records);
      sink.applyResults(worktreeId, revision, records, { checkpointId: null });
    };
    const putClosure = (testFile: TestFileRef, paths: readonly string[]) =>
      store.testFiles.put({
        testFile,
        closure: { testFile, paths, complete: true, method: METHOD },
        updatedAt: T0,
        updatedBy: worktreeId,
      });
    const writeReport = (commit: string, revision: number) =>
      writeCommitReports(store.meta, worktreeId, commit, {
        commit,
        revision,
        at: now,
        tests: { files: 1, failures: 0, notDetermined: 0, running: 0, unknown: 0 },
      });
    const delivery = (harness: HarnessProcess = H1, ver = "0.1.705"): HarnessDelivery =>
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
      squealVersion: "0.1.705",
      pollIntervalMs: 10,
    });

    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify({ ...CODE_OFF }));
    mkdirSync(join(repo.main, "src"), { recursive: true });
    writeFileSync(join(repo.main, "src/orphan.ts"), "export const orphan = 1;\n");
    store.meta.set(omittedTestFilesMetaKey(worktreeId), "0");
    const r1 = rev("src/x.ts");
    setKey(store, "u1", { file: FAST, worktreeId });
    setKey(store, "s1", { file: SLOW, worktreeId });
    putClosure(FAST, ["src/a.ts"]);
    putClosure(SLOW, []);
    apply(r1, [
      result(UNIT, "pass", { key: "u1", worktreeId, revision: r1 }),
      result(E2E, "pass", { key: "s1", worktreeId, revision: r1 }),
    ]);
    await delivery().register(C1, { atStart: true, inTurn: true });
    now += 100;
    await delivery(H2, "0.1.706").register(C2, { atStart: true, inTurn: true });

    const seen = new Set<WorktreeMetaRow>();
    let prev = snapshot(store, worktreeId);
    const step = (expected: Partial<Record<WorktreeMetaRow, string | null>>) => {
      const next = snapshot(store, worktreeId);
      const changed: Partial<Record<WorktreeMetaRow, string | null>> = {};
      for (const row of SESSION_ROWS) if (next[row] !== prev[row]) changed[row] = next[row];
      prev = next;
      expect(changed).toEqual(expected);
      for (const row of Object.keys(expected) as WorktreeMetaRow[]) seen.add(row);
    };

    // 9. Commit report told (and group tiers with checks policy).
    now += 100;
    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify(POLICY));
    writeReport("aaa1111", r1);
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
      viewMark: '{"s1\\nmain":{"mark":2,"at":2000000},"s2\\nmain":{"mark":2,"at":2000300}}',
    });

    // 10b. Test files listed again; owed counts paid on C2's next delivery.
    now += 100;
    setKey(store, "u1", { file: FAST, worktreeId, pending: null });
    setKey(store, "s1", { file: SLOW, worktreeId, pending: null });
    writeReport("bbb2222", r1);
    expect((await delivery(H2, "0.1.706").onToolBoundary(C2))?.countsOwed).toBeDefined();
    step({ commitTold: '{"s1\\nmain":"aaa1111","s2\\nmain":"bbb2222"}', countsOwed: "{}" });

    // 11. Uncovered path told.
    now += 100;
    rev("src/orphan.ts");
    const uncovered = await withContext({ session_id: "s1" }, location, hookDeps(), (ctx) =>
      ctx.write(() => uncoveredEditLine(ctx)),
    );
    expect(uncovered).toContain("src/orphan.ts");
    step({ uncoveredTold: '{"s1\\nmain":["src/orphan.ts"]}' });

    // 12. Test-command deny.
    now += 100;
    const cmd = testCommandOf(location, readPolicy(repo.main), {
      toolName: "Bash",
      command: "npx vitest run src/a.test.ts",
      cwd: repo.main,
    });
    if (cmd === null) throw new Error("expected recognized test command");
    const denied = await withContext({ session_id: "s1" }, location, hookDeps(), (ctx) =>
      denyCurrentTestCommand(ctx, cmd, now),
    );
    expect(denied).not.toBeNull();
    step({ testCommandDenied: '{"s1\\nmain":2}' });

    // 13. Stop with a hold counted.
    now += 100;
    const r3 = rev("src/a.ts");
    setKey(store, "s2", { file: SLOW, worktreeId, pending: "queued" });
    sink.refresh(worktreeId, r3, { checkpointId: null });
    expect(
      await stopTurn({ session_id: "s1", stopHookActive: false }, location, hookDeps()),
    ).toMatchObject({ block: expect.any(String) });
    step({
      commitTold: '{"s1\\nmain":"bbb2222","s2\\nmain":"bbb2222"}',
      groupTiersTold:
        '{"s1\\nmain":"[[\\"e2e\\",\\"waiting\\"],[\\"ci\\",\\"current\\"]]","s2\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]"}',
      revisionTold: '{"s1\\nmain":3,"s2\\nmain":1}',
      turn: '{"s1\\nmain":{"turn":"in-turn","stopHolds":1},"s2\\nmain":{"turn":"in-turn"}}',
    });

    // 13b. Leaving mark seeded (as session-rows-life.test.ts seeds it) before prompt clears it.
    now += 100;
    store.transaction(() => markLeaving(store, C1, now));
    step({ leaving: '{"s1\\nmain":{"at":2000800}}' });

    // 14. Prompt (clears stopHolds and leaving, starts turn).
    now += 100;
    await submitPrompt({ session_id: "s1" }, location, hookDeps(), { register: true });
    step({
      leaving: "{}",
      turn: '{"s1\\nmain":{"turn":"in-turn"},"s2\\nmain":{"turn":"in-turn"}}',
    });

    // 15a. endTurn with a handoff (while FAST is queued and SLOW is settled).
    now += 100;
    const r4 = rev("src/a.ts");
    setKey(store, "s2", { file: SLOW, worktreeId, pending: null });
    apply(r4, [result(E2E, "pass", { key: "s2", worktreeId, revision: r4 })]);
    setKey(store, "u2", { file: FAST, worktreeId, pending: "queued" });
    recordRekeyed(store, worktreeId, [{ id: testFileId(FAST), open: r4, moved: r4 }], []);
    expect(await delivery().endTurn(C1, { handoff: true })).toBe(true);
    step({
      turn: '{"s1\\nmain":{"turn":"idle","testFiles":["\\u0000src/a.test.ts"],"newTestFiles":false,"keys":{"\\u0000src/a.test.ts":"u2"},"revision":4,"handoff":{"at":2001000}},"s2\\nmain":{"turn":"in-turn"}}',
    });

    // 15b. Waiting Stop entry records stopWait at the same clock tick as the handoff.
    expect(await stopSlow({ session_id: "s1" }, location, hookDeps())).toBeNull();
    step({ stopWait: '{"s1\\nmain":{"registeredAt":2000000,"claude-code":"0.1.705"}}' });

    // 16. Waiter's delivery wakes idle consumer on pending FAST failure.
    now += 100;
    setKey(store, "u2", { file: FAST, worktreeId, pending: null });
    apply(r4, [result(UNIT, "fail", { key: "u2", worktreeId, revision: r4 })]);
    expect(
      (await delivery().waitForDelta(C1, { timeoutMs: 1_000 }))?.entries.map((e) => e.kind),
    ).toEqual(["pass-to-fail"]);
    step({
      edits: '{"s1\\nmain":{"since":1,"said":true},"s2\\nmain":{"since":1,"said":false}}',
      groupTiersTold:
        '{"s1\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]","s2\\nmain":"[[\\"e2e\\",\\"current\\"],[\\"ci\\",\\"current\\"]]"}',
      revisionTold: '{"s1\\nmain":4,"s2\\nmain":1}',
      turn: '{"s1\\nmain":{"turn":"in-turn"},"s2\\nmain":{"turn":"in-turn"}}',
    });

    expect([...seen].sort()).toEqual([
      "commitTold",
      "countsOwed",
      "edits",
      "groupTiersTold",
      "leaving",
      "revisionTold",
      "stopWait",
      "testCommandDenied",
      "turn",
      "uncoveredTold",
      "viewMark",
    ]);
  });
});
