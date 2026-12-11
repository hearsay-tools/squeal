import type { TestCheckId } from "../../../src/core/types/check.js";
import type { Consumer } from "../../../src/core/types/delivery.js";

/*
 * Row 032-03: the fixed values the scratch rows are written with. No id,
 * token or time here comes from a random source or the clock.
 */

/** The pinned clock: 2025-12-10T21:33:20Z, then one second per step. */
export const T0 = 1_765_402_400_000;
export const at = (step: number): number => T0 + step * 1_000;

/** A worktree id as `fs/git-layout.ts` makes one: 16 hex digits. */
export const WORKTREE = "0123456789abcdef";
export const OTHER = "fedcba9876543210";
export const ROOT = "/home/user/project";
export const PROJECT = "";
export const TEST_FILE = { project: PROJECT, path: "test/a.test.ts" };
export const KEY = "k-contract-1";
export const ENV_HASH = "env-contract-1";
export const RUN = "run-0001";
export const CHECKPOINT = "checkpoint-0001";
export const COMMIT = "0123456789abcdef0123456789abcdef01234567";
export const FINGERPRINT = "AssertionError: expected 1 to be 2 @ test/a.test.ts:3:5";
export const CONSUMER: Consumer = { worktreeId: WORKTREE, sessionId: "session-1", agentId: "main" };

export const FAILING: TestCheckId = {
  kind: "test",
  project: PROJECT,
  testPath: TEST_FILE.path,
  fullName: "ledger > settles",
};
export const PASSING: TestCheckId = { ...FAILING, fullName: "ledger > opens" };
