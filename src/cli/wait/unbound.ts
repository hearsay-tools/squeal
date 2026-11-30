import { testFileId } from "../../core/keys/reverse-index.js";
import { readRemoteSummary, unboundNotRun } from "../../core/status/remote-status.js";
import type { WorktreeId } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { Store } from "../../core/types/store.js";

/*
 * Spec 026 D21.4, D29.2 (row 026-70): a listed worktree whose stack is
 * bound to no pool, waiting for a lease or under `whenFull: "not-run"`,
 * runs none of its queued files until a lease is claimed or the next code
 * edit or `squeal run`. A named wait holding for such files would hold to
 * its deadline, so they decide it at once, with no verdict; their standing
 * names what holds them (`remote-unbound`). As the unlisted case does
 * (`listingOf`), from the summary the daemon records.
 */

/**
 * Whether every pending file of `held` is queued while the stack is bound
 * to no pool: none is running, and the summary names a lease wait or the
 * no-pool state (`unboundNotRun`). `pending`: how many of them are pending.
 */
export function heldByUnboundStack(
  store: Store,
  worktreeId: WorktreeId,
  held: readonly TestFileRef[],
  pending: number,
): boolean {
  if (pending === 0 || unboundNotRun(readRemoteSummary(store, worktreeId)) === null) return false;
  const ids = new Set(held.map(testFileId));
  const rows = store.testFileKeys.list(worktreeId, held);
  return rows.every((row) => !ids.has(testFileId(row.testFile)) || row.pending !== "running");
}
