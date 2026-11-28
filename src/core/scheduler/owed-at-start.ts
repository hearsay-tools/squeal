import { failureKeysOnce, heldFailure } from "../state/inherited.js";
import type { WorktreeId } from "../types/common.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import { readHeldFiles } from "./held.js";

/*
 * Spec 026 D14.3 (row 026-44): the store's part of the work a dormant start
 * owes, which wakes the remote at once: a row the last daemon handed over
 * pending, a file a heal left held (`held.ts`), and a held failure, a row
 * whose key holds another worktree's fail this worktree never confirmed
 * (spec 001 D6, `heldFailure`): no result stands for it here until a local
 * run, so the baseline queues it. Read with no write; a dirty test-relevant
 * path and a queued retry are the scheduler's to tell.
 */

export function storeOwesAtStart(
  store: Store,
  worktreeId: WorktreeId,
  rows: readonly TestFileKeyRecord[] = store.testFileKeys.list(worktreeId),
): boolean {
  if (rows.some((row) => row.pending !== null)) return true;
  if (readHeldFiles(store, worktreeId).length > 0) return true;
  const failureKeys = failureKeysOnce(store, worktreeId);
  return rows.some(
    // `usedAt` 0: reading for a wake is not a lookup hit (D8).
    (row) =>
      row.key !== null &&
      heldFailure(store, worktreeId, store.results.byKey(row.key, 0), failureKeys) !== undefined,
  );
}
