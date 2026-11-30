import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { DaemonAsked } from "../../src/core/commit-side/daemon.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { CommitAskState } from "../../src/core/types/commit-ask.js";
import type {
  AbsolutePath,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { result } from "../store/helpers.js";

/*
 * Spec 023 (card 3, row 023-98): shared scratch-store and asked-value builders
 * for the `daemonFacts` unit tests.
 */

export const COMMIT = "1234567890abcdef1234567890abcdef12345678";
export const TREE_ID = "commit-wt" as WorktreeId;
export const OTHER_WT = "other-wt" as WorktreeId;
export const TEST: TestFileRef = { project: "", path: "test/a.test.ts" as RelativePath };
export const OTHER: TestFileRef = { project: "", path: "test/b.test.ts" as RelativePath };
export const KEY_A: CheckKey = "key-a";
export const KEY_B: CheckKey = "key-b";

export function withScratchStore(body: (store: Store) => void): void {
  const dir = mkdtempSync(join(tmpdir(), "squeal-daemon-facts-"));
  const store = openStore(dir);
  if (isStoreOpenFailure(store)) {
    rmSync(dir, { recursive: true, force: true });
    throw new Error(store.reason);
  }
  try {
    body(store);
  } finally {
    store.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

export function baseAsked(overrides: Partial<DaemonAsked> = {}): DaemonAsked {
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

export function queuedAsk(overrides: Partial<CommitAskState> = {}): CommitAskState {
  return {
    owner: "ask-1",
    phase: "queued",
    files: [],
    readers: {},
    problems: [],
    ...overrides,
  };
}

export function rowsOf(store: Store | null, worktreeId: WorktreeId = TREE_ID) {
  return store === null ? [] : store.testFileKeys.list(worktreeId);
}

export function putRow(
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

export function putPass(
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
