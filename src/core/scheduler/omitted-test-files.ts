import type { WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import type { SchedulerContext } from "./context.js";
import { listingGap } from "./runner-gate.js";
import type { RunnerPartBound } from "./runner-work-bound.js";

/*
 * Spec 005 D8 step 3, task 005-26: how many test files the worktree's last
 * successful listing left out because Squeal does not run them (Vitest's
 * typecheck files). A Vitest command the hook would answer for runs them
 * too, so it is answered only while this is zero. A failed listing keeps the
 * row, as it keeps the list, and so does one a deferred runner left out
 * (`listingGap`); a daemon that wrote none leaves it absent.
 */

/** `meta` key of a worktree's left-out count. */
export function omittedTestFilesMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("omittedTestFiles", worktreeId);
}

/** The count the last listing recorded; `null` when none did or the row is unreadable. */
export function readOmittedTestFiles(store: Store, worktreeId: WorktreeId): number | null {
  const raw = store.meta.get(omittedTestFilesMetaKey(worktreeId));
  const count = raw === null ? Number.NaN : Number(raw);
  return Number.isInteger(count) && count >= 0 ? count : null;
}

/** A listing and how many files it left out (`null`: a deferred runner not listed yet). */
export interface TestFileListing {
  readonly listed: readonly TestFileRef[];
  readonly omitted: number | null;
}

/**
 * `runner.testFiles()` within `bound`, with the count it left out. It
 * writes nothing (row 011-498, gh-371): a store write inside the runner
 * call's `tryRunner` read a busy store's refusal as a failed listing. The
 * caller records the count (`recordOmittedTestFiles`) in its retried step.
 */
export async function listTestFilesOf(
  context: Pick<SchedulerContext, "runner">,
  bound: RunnerPartBound,
): Promise<TestFileListing> {
  const { runner } = context;
  const listed = await bound.call(() => runner.testFiles());
  // Review 0.1.616-r2 N1: a deferred runner not listed yet has no count; the row stays.
  const omitted = listingGap(listed) === null ? runner.traits.omittedTestFiles() : null;
  return { listed, omitted };
}

/** Records how many files the last listing left out (`readOmittedTestFiles`). */
export function recordOmittedTestFiles(store: Store, worktreeId: WorktreeId, count: number): void {
  store.meta.set(omittedTestFilesMetaKey(worktreeId), String(count));
}
