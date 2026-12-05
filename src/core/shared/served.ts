import { createHash } from "node:crypto";
import { worktreeEnvironments } from "../store/environments.js";
import type { WorktreeId } from "../types/common.js";
import type { Store } from "../types/store.js";

/*
 * Row 018-44 (`research/live-saving.md` Q3): the worktrees of one clone
 * share one store, and each environment's keys keep their own import record
 * (D5): the reader imports an export under an id of the export file and
 * this worktree's environments. Row 018-79: whether a held import serves
 * this worktree is its own re-key of it (`rekey-here.ts`), never another
 * worktree's.
 */

/**
 * The id of the reader's import of the export file `fileHash`: one of the
 * file and this worktree's environments, so a worktree in equal environments
 * takes the same id, and one whose environments changed takes another. The
 * first import gets it too (review 0.1.459 B1): with a file-only id, a
 * restart in the same environment could not tell its own import, and
 * fetched the export again when no file re-keyed. Imports under the
 * file-only id, from `squeal import` or an earlier Squeal, still read.
 */
export function importIdHere(store: Store, worktreeId: WorktreeId, fileHash: string): string {
  return ownId(fileHash, environmentsOf(store, worktreeId));
}

/** `worktreeId`'s environment hash of each project, as one text. */
function environmentsOf(store: Store, worktreeId: WorktreeId): string {
  return JSON.stringify(worktreeEnvironments(store, worktreeId).map((e) => [e.project, e.hash]));
}

/** The id of a worktree's own import of `fileHash` in `environments` (`environmentsOf`). */
function ownId(fileHash: string, environments: string): string {
  return createHash("sha256").update(`${fileHash}\n${environments}`).digest("hex").slice(0, 16);
}
