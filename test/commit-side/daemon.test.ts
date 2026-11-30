import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { type DaemonAsked, daemonFacts } from "../../src/core/commit-side/daemon.js";
import { type CommitSideOutage, decide } from "../../src/core/commit-side/side.js";
import { worktreeIdOfRealPath } from "../../src/core/fs/git-layout.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { CommitAskState } from "../../src/core/types/commit-ask.js";
import type {
  AbsolutePath,
  CommitSha,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { result } from "../store/helpers.js";

/*
 * Spec 023 (card 3, row 023-98): unit tests for `daemonFacts` over a scratch
 * store, covering every fact gathered for the commit daemon adapter and rule
 * precedence orders O1 and O2.
 */

const COMMIT = "1234567890abcdef1234567890abcdef12345678";
const TREE_ID = "commit-wt" as WorktreeId;
const OTHER_WT = "other-wt" as WorktreeId;
const TEST: TestFileRef = { project: "", path: "test/a.test.ts" as RelativePath };
const OTHER: TestFileRef = { project: "", path: "test/b.test.ts" as RelativePath };
const KEY_A: CheckKey = "key-a";
const KEY_B: CheckKey = "key-b";

const dirs: string[] = [];

afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function withScratchStore(body: (store: Store) => void): void {
  const dir = mkdtempSync(join(tmpdir(), "squeal-daemon-facts-"));
  dirs.push(dir);
  const store = openStore(dir);
  if (isStoreOpenFailure(store)) throw new Error(store.reason);
  try {
    body(store);
  } finally {
    store.close();
  }
}

function baseAsked(overrides: Partial<DaemonAsked> = {}): DaemonAsked {
  return {
    root: "/tmp/squeal-nonexistent-commit-tree" as AbsolutePath,
    setup: { phase: "ready" },
    asks: [],
    files: [],
    pending: new Set(),
    problems: [],
    groupOf: () => "tests",
    ...overrides,
  };
}

function queuedAsk(overrides: Partial<CommitAskState> = {}): CommitAskState {
  return {
    owner: "ask-1",
    phase: "queued",
    files: [],
    readers: {},
    problems: [],
    ...overrides,
  };
}

function putRow(
  store: Store,
  testFile: TestFileRef,
  key: CheckKey | null,
  pending: "queued" | "running" | null = null,
  worktreeId: WorktreeId = TREE_ID,
): void {
  store.testFileKeys.upsertMany([
    { worktreeId, testFile, key, revision: 1 as RevisionNumber, pending },
  ]);
}

function putPass(
  store: Store,
  testFile: TestFileRef,
  key: CheckKey,
  worktreeId: WorktreeId,
  recordedAt = 100,
  fullName = "value",
): void {
  store.results.putMany([
    result({ kind: "test", project: testFile.project, testPath: testFile.path, fullName }, key, {
      outcome: "pass",
      worktreeId,
      runId: `run-${worktreeId}-${recordedAt}`,
      recordedAt,
    }),
  ]);
}

describe("daemonFacts (row 023-98)", () => {
  it("gathers an unkeyed row (key: null) as not determined, unkeyed", () => {
    withScratchStore((store) => {
      putRow(store, TEST, null);
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        inCommit: () => true,
        selection: false,
      });
      const file = facts.file(TEST);
      expect(file.listing).toEqual({ kind: "unkeyed", at: "read" });
      expect(decide(facts.side, file)).toEqual({
        state: "not determined",
        why: { kind: "unkeyed", at: "read" },
      });
    });
  });

  it("gathers records at a keyed row and marks records written by the commit worktree", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putPass(store, TEST, KEY_A, TREE_ID, 200, "first");
      putPass(store, TEST, KEY_A, OTHER_WT, 100, "second");
      putPass(store, OTHER, KEY_B, OTHER_WT, 150);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        inCommit: () => true,
        selection: false,
      });

      const testFile = facts.file(TEST);
      expect(testFile.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(testFile.records?.map((r) => r.byTree).sort()).toEqual([false, true]);
      expect(decide(facts.side, testFile)).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
        ranHere: true,
      });

      const otherFile = facts.file(OTHER);
      expect(otherFile.records?.map((r) => r.byTree)).toEqual([false]);
      expect(decide(facts.side, otherFile)).toMatchObject({
        state: "result",
        key: KEY_B,
        byTree: false,
        ranHere: false,
      });
    });
  });

  it("derives treeId from asked.root when treeId is omitted", () => {
    withScratchStore((store) => {
      const root = "/tmp/squeal-missing-commit-wt-for-test" as AbsolutePath;
      const derived = worktreeIdOfRealPath(root);
      putRow(store, TEST, KEY_A, null, derived);
      putPass(store, TEST, KEY_A, derived);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ root }),
        inCommit: () => true,
      });
      expect(decide(facts.side, facts.file(TEST))).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
      });
    });
  });

  it("maps every CommitSetup phase and unreached problems onto side.setup", () => {
    withScratchStore((store) => {
      const changed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          setup: { phase: "changed", path: "src/a.ts" as RelativePath, by: "install" },
        }),
        treeId: TREE_ID,
        inCommit: () => true,
      });
      expect(changed.side.setup).toEqual({
        phase: "changed",
        changed: { path: "src/a.ts", by: "install" },
      });
      expect(decide(changed.side, changed.file(TEST))).toEqual({
        state: "not comparable",
        why: { kind: "changed", changed: { path: "src/a.ts", by: "install" }, condition: false },
      });

      for (const phase of ["install", "starting"] as const) {
        const installing = daemonFacts(store, {
          commit: COMMIT,
          asked: baseAsked({ setup: { phase } }),
          treeId: TREE_ID,
          inCommit: () => true,
        });
        expect(installing.side.setup).toEqual({ phase: "installing" });
        expect(decide(installing.side, installing.file(TEST))).toEqual({
          state: "pending",
          key: "",
          phase: "setting up",
        });
      }

      const failed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ setup: { phase: "failed", text: "install: exit 1" } }),
        treeId: TREE_ID,
        inCommit: () => true,
      });
      expect(failed.side.setup).toEqual({ phase: "failed", text: "install: exit 1" });
      expect(decide(failed.side, failed.file(TEST))).toEqual({
        state: "not run",
        why: { kind: "setup", text: "install: exit 1" },
      });

      const problem = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked({ root: null, setup: null, problems: ["daemon busy"], late: true }),
        inCommit: () => true,
      });
      expect(problem.side.setup).toEqual({
        phase: "unreached",
        why: { kind: "problem", text: "daemon busy", late: true },
      });
      expect(decide(problem.side, problem.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "unreached", why: { kind: "problem", text: "daemon busy", late: true } },
      });

      const none = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked({ root: null, setup: null, problems: [] }),
        inCommit: () => true,
      });
      expect(none.side.setup).toEqual({ phase: "unreached", why: { kind: "none" } });
      expect(decide(none.side, none.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "unreached", why: { kind: "none" } },
      });
    });
  });

  it("gathers ownOnly folder-reader facts so foreign-only records are not comparable and own records pass", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putPass(store, TEST, KEY_A, OTHER_WT);
      putPass(store, OTHER, KEY_B, OTHER_WT, 100, "first");
      putPass(store, OTHER, KEY_B, TREE_ID, 200, "second");

      const ask = queuedAsk({
        ownOnly: [
          { ref: TEST, reason: "needs fixtures/: other worktree" },
          { ref: OTHER, reason: "needs fixtures/: other worktree" },
        ],
      });
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [ask] }),
        treeId: TREE_ID,
        inCommit: () => true,
      });

      expect(facts.file(TEST).ownOnly).toBe("needs fixtures/: other worktree");
      expect(decide(facts.side, facts.file(TEST))).toEqual({
        state: "not comparable",
        why: { kind: "own only", text: "needs fixtures/: other worktree" },
      });
      expect(decide(facts.side, facts.file(OTHER))).toMatchObject({
        state: "result",
        key: KEY_B,
        byTree: true,
      });
    });
  });

  it("gathers pending from asked.pending for queued files and from row.pending otherwise", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, "running");
      putRow(store, OTHER, KEY_B, "running");

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          files: [TEST],
          pending: new Set([testFileId(TEST), testFileId(OTHER)]),
        }),
        treeId: TREE_ID,
        inCommit: () => true,
      });

      // Queued file in asked.pending reads "queued" before row.pending.
      expect(facts.file(TEST).pending).toBe("queued");
      expect(decide(facts.side, facts.file(TEST))).toEqual({
        state: "pending",
        key: KEY_A,
        phase: "queued",
      });

      // Unqueued file ignores asked.pending and keeps row.pending.
      expect(facts.file(OTHER).pending).toBe("running");
      expect(decide(facts.side, facts.file(OTHER))).toEqual({
        state: "pending",
        key: KEY_B,
        phase: "running",
      });
    });
  });

  it("gathers selection flag and per-file closure completeness", () => {
    withScratchStore((store) => {
      const third: TestFileRef = { project: "node", path: "test/c.test.ts" as RelativePath };
      const fourth: TestFileRef = { project: "node", path: "test/d.test.ts" as RelativePath };
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putRow(store, third, "key-c");
      putRow(store, fourth, "key-d");

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          asks: [queuedAsk()],
          files: [TEST],
          incomplete: { node: [third.path] },
        }),
        treeId: TREE_ID,
        inCommit: () => true,
        selection: true,
      });

      expect(facts.side.selection).toBe(true);
      expect(decide(facts.side, facts.file(TEST))).toEqual({ state: "no result", key: KEY_A });
      expect(decide(facts.side, facts.file(OTHER))).toEqual({
        state: "not selected",
        key: KEY_B,
        closure: "unchecked",
      });
      expect(decide(facts.side, facts.file(third))).toEqual({
        state: "not selected",
        key: "key-c",
        closure: "incomplete",
      });
      expect(decide(facts.side, facts.file(fourth))).toEqual({
        state: "not selected",
        key: "key-d",
        closure: "complete",
      });

      // Without a queued ask, selection is false even when input.selection is true.
      const waiting = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [queuedAsk({ phase: "selecting" })] }),
        treeId: TREE_ID,
        inCommit: () => true,
        selection: true,
      });
      expect(waiting.side.selection).toBe(false);
      expect(decide(waiting.side, waiting.file(OTHER))).toEqual({ state: "no result", key: KEY_B });
    });
  });

  it("gathers projectSetup and kept only for queued files, without dropping facts under pending", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, "running");
      putRow(store, OTHER, KEY_B, null);
      store.knownStates.upsertMany([
        {
          worktreeId: TREE_ID,
          check: { kind: "setup", project: "", testPath: "" },
          outcome: "fail",
          validity: "current",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: COMMIT as CommitSha,
          origin: null,
          durationMs: 10 as EpochMs,
          location: null,
          summary: "db down",
          fingerprint: null,
        },
        {
          worktreeId: TREE_ID,
          check: { kind: "file", project: "", testPath: TEST.path },
          outcome: "unknown",
          validity: "unknown",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: COMMIT as CommitSha,
          origin: null,
          durationMs: null,
          location: null,
          summary: "worker exited 1",
          fingerprint: null,
        },
        {
          worktreeId: TREE_ID,
          check: { kind: "file", project: "", testPath: OTHER.path },
          outcome: "unknown",
          validity: "unknown",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: COMMIT as CommitSha,
          origin: null,
          durationMs: null,
          location: null,
          summary: "worker exited 1",
          fingerprint: null,
        },
      ]);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST], groupOf: () => "unit" }),
        treeId: TREE_ID,
        inCommit: () => true,
      });

      // Queued file carries pending, projectSetup and kept together; decide picks pending first.
      const testFile = facts.file(TEST);
      expect(testFile.pending).toBe("running");
      expect(testFile.projectSetup).toEqual({ group: "unit", text: "db down" });
      expect(testFile.kept).toEqual({ kind: "summary", summary: "worker exited 1" });
      expect(decide(facts.side, testFile)).toEqual({
        state: "pending",
        key: KEY_A,
        phase: "running",
      });

      // Unqueued file does not gather projectSetup or kept.
      const otherFile = facts.file(OTHER);
      expect(otherFile.projectSetup).toBeUndefined();
      expect(otherFile.kept).toBeUndefined();
      expect(decide(facts.side, otherFile)).toEqual({ state: "no result", key: KEY_B });
    });
  });

  it("gathers unlisted reasons as data (openFailed, dormant, lease wait, outage) and clears once listingDone", () => {
    withScratchStore((store) => {
      // 1. openFailed
      const opened = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ openFailed: "vitest crashed" }),
        treeId: TREE_ID,
        inCommit: () => true,
      });
      expect(opened.side.unlisted).toEqual({ kind: "open failed", detail: "vitest crashed" });
      expect(decide(opened.side, opened.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "listing incomplete", why: { kind: "open failed", detail: "vitest crashed" } },
      });

      // 2. dormant remote (plain and lease wait)
      writeRemoteSummary(store, TREE_ID, `agent37 ${DORMANT_TEXT}`);
      const dormant = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        inCommit: () => true,
      });
      expect(dormant.side.unlisted).toEqual({ kind: "dormant", pools: null });

      writeRemoteSummary(store, TREE_ID, "agent37 dormant: waiting for lease: pool-a");
      const leaseWait = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        inCommit: () => true,
      });
      expect(leaseWait.side.unlisted).toEqual({ kind: "dormant", pools: "pool-a" });

      // 3. remote outage through outageOf, carrying the daemon's worktree root
      const wtRoot = "/tmp/commit-wt-dir" as AbsolutePath;
      store.worktrees.upsert({
        id: TREE_ID,
        root: wtRoot,
        commonDir: "/tmp/repo/.git" as AbsolutePath,
        isMain: false,
        registeredAt: 100 as EpochMs,
        daemon: null,
      });
      writeRemoteSummary(store, TREE_ID, "command cmd:lan-1: refused (slow disk)");
      const outage: CommitSideOutage = {
        remote: "cmd:lan-1",
        state: "refused",
        reason: "slow disk",
        since: null,
      };
      const withOutage = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        inCommit: () => true,
        outageOf: () => outage,
      });
      expect(withOutage.side.unlisted).toEqual({ kind: "outage", outage, root: wtRoot });

      // 4. absent file beats incomplete listing when setup is ready
      expect(
        decide(withOutage.side, {
          ...withOutage.file(TEST),
          inCommit: false,
        }),
      ).toEqual({ state: "absent", detail: null });

      // 5. Once listing completed (a row exists), unlisted is cleared.
      putRow(store, OTHER, KEY_B);
      const listed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ openFailed: "stale" }),
        treeId: TREE_ID,
        inCommit: () => true,
        outageOf: () => outage,
      });
      expect(listed.side.unlisted).toBeUndefined();
      expect(decide(listed.side, listed.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "no runner lists it", source: "daemon" },
      });
    });
  });

  it("O1: a file with a row keeps its result or unkeyed state under failed, installing or unreached setup", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID);
      const unkeyed: TestFileRef = { project: "", path: "test/u.test.ts" as RelativePath };
      putRow(store, unkeyed, null);

      const setups = [
        {
          label: "failed",
          asked: baseAsked({ setup: { phase: "failed", text: "install: exit 1" } }),
          unlistedState: { state: "not run", why: { kind: "setup", text: "install: exit 1" } },
        },
        {
          label: "installing",
          asked: baseAsked({ setup: { phase: "install" } }),
          unlistedState: { state: "pending", key: "", phase: "setting up" },
        },
        {
          label: "unreached",
          asked: baseAsked({ setup: null, problems: ["commit daemon busy"] }),
          unlistedState: {
            state: "not determined",
            why: { kind: "unreached", why: { kind: "problem", text: "commit daemon busy" } },
          },
        },
      ] as const;

      for (const { asked, unlistedState } of setups) {
        const facts = daemonFacts(store, {
          commit: COMMIT,
          asked,
          treeId: TREE_ID,
          inCommit: () => true,
        });
        // Adapter gathers both the setup and each file's row; decide enforces O1.
        expect(facts.side.setup?.phase).not.toBe("ready");
        expect(decide(facts.side, facts.file(TEST))).toMatchObject({
          state: "result",
          key: KEY_A,
          byTree: true,
        });
        expect(decide(facts.side, facts.file(unkeyed))).toEqual({
          state: "not determined",
          why: { kind: "unkeyed", at: "read" },
        });
        expect(decide(facts.side, facts.file(OTHER))).toEqual(unlistedState);
      }
    });
  });

  it("O2: a daemon refusal precedes a missing row and a key: null row", () => {
    withScratchStore((store) => {
      putRow(store, OTHER, null);
      const ask = queuedAsk({
        refused: [
          { ref: TEST, reason: "needs src/gen-absent.ts" },
          { ref: OTHER, reason: "needs src/gen-unkeyed.ts" },
        ],
      });
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [ask] }),
        treeId: TREE_ID,
        inCommit: () => true,
      });

      const missing = facts.file(TEST);
      expect(missing.daemonRefused).toBe("needs src/gen-absent.ts");
      expect(missing.listing).toEqual({ kind: "unlisted" });
      expect(decide(facts.side, missing)).toEqual({
        state: "not comparable",
        why: { kind: "daemon refused", text: "needs src/gen-absent.ts" },
      });

      const unkeyed = facts.file(OTHER);
      expect(unkeyed.daemonRefused).toBe("needs src/gen-unkeyed.ts");
      expect(unkeyed.listing).toEqual({ kind: "unkeyed", at: "read" });
      expect(decide(facts.side, unkeyed)).toEqual({
        state: "not comparable",
        why: { kind: "daemon refused", text: "needs src/gen-unkeyed.ts" },
      });
    });
  });
});
