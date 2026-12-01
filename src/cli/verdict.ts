import { worktreeLiveness } from "../core/presence/heartbeat.js";
import { type CheckCounts, checkPartsText } from "../core/status/checks.js";
import { readHolds } from "../core/status/holds.js";
import { unknownFileText } from "../core/status/unknown-files.js";
import { plural } from "../core/text.js";
import type { EpochMs, RevisionNumber, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { StatusHold } from "../core/types/standing.js";
import type { StatusResult } from "../core/types/status.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import type {
  FileClasses,
  FileVerdict,
  NoVerdictReason,
  SelectionResult,
  SelectionWord,
  WorktreeReads,
} from "../core/types/verdict.js";
import {
  codeOf,
  countsOf,
  gapOf,
  resultCode,
  resultOf,
  verdictOf,
} from "../core/verdict/decide.js";
import { readCounted, readingOf, readSelected } from "../core/verdict/reads.js";
import type { NamedPath, NamedSelection } from "./named-selection.js";
import type { SyncState } from "./status-sync.js";
import { passReached } from "./wait/synced.js";

// Re-exported for row 011-476 so callers keep their imports; row 011-478 removes these.
export type { FileClasses, FileVerdict, NoVerdictReason, SelectionResult, SelectionWord };
export { codeOf as verdictCode, resultCode };

/**
 * Row 011-398 (gh-232, spec 005 D2): whether listing a revision cannot change
 * which files a named selection holds: every named path is a test file the
 * worktree lists, which selects itself. A source path selects the files that
 * read it, and an unmatched or not-run path may become a test file, so the
 * listing can change those; a selection of none of them is fixed.
 */
export function fixedSelection(paths: readonly Pick<NamedPath, "kind">[]): boolean {
  return paths.every((path) => path.kind === "test-file");
}

/**
 * Row 011-401 (gh-242): whether the read that ended a named wait or snapshot
 * may hold an incomplete list, and the revision Squeal catches up with. A
 * selection that is not fixed (`fixedSelection`) may grow while the runner
 * has not listed the revision (`unlisted`), or while the daemon's pass over
 * the edits made before the read is not stored (`unsynced`): its readers
 * then come from stored closures. `null`: the list is complete.
 */
export function selectionPartial(read: {
  readonly paths: readonly Pick<NamedPath, "kind">[];
  readonly verdict: FileClasses;
  readonly sync: SyncState;
  readonly snapshot?: boolean;
}): { readonly revision: RevisionNumber | null } | null {
  const { paths, verdict, sync } = read;
  if (fixedSelection(paths)) return null;
  if (verdict.unlisted) return { revision: verdict.revision };
  if (!unsynced(sync, verdict.revision, read.snapshot)) return null;
  return { revision: sync.state === "synced" ? sync.revision : null };
}

/** `selection` with `partial` set when `selectionPartial` finds its list may be incomplete. */
export function withPartial(
  selection: NamedSelection,
  verdict: FileClasses,
  sync: SyncState,
  snapshot = false,
): NamedSelection {
  const partial = selectionPartial({ paths: selection.paths, verdict, sync, snapshot });
  return partial === null ? selection : { ...selection, partial };
}

/**
 * The classes of `files`, or of every test file the worktree lists when
 * `null`, read from their own states and rows only: a wait's poll reads
 * this, never every state of the worktree for a few files (task 011-42).
 * `fixed`: `files` is a named set the listing cannot add to (`fixedSelection`).
 */
export function readClasses(
  store: Store,
  worktreeId: WorktreeId,
  files: readonly TestFileRef[] | null = null,
  fixed = false,
): FileClasses {
  return countsOf(readSelected(store, worktreeId, files, fixed));
}

/**
 * Reads the verdict on `files`, or on every test file the worktree lists when
 * `null`, each file classed by `fileAnswer`. It counts every state: a failed
 * global setup is no test file's and counts for its project's files (task
 * 001-382). `fixed` as `readClasses`'. Row 011-411 (gh-250): a caller that
 * built the snapshot passes the worktree's rows and header it read
 * (`reads`), so no state is read again; spec 025 D11 (row 025-11): another
 * counts them by SQL (`readWorktreeStates`), never a `KnownState` per check.
 */
export function readVerdict(
  store: Store,
  worktreeId: WorktreeId,
  files: readonly TestFileRef[] | null = null,
  fixed = false,
  reads?: Pick<WorktreeReads, "states" | "keys" | "header">,
): FileVerdict {
  const reading =
    reads === undefined
      ? readCounted(store, worktreeId, files, fixed)
      : readingOf(store, worktreeId, reads, files, fixed);
  return verdictOf(reading).counts;
}

/** What `selectionResult` reads of a named wait's or snapshot's last read. */
export interface SelectionRead {
  readonly outcome:
    | "settled"
    | "focused"
    | "unmatched"
    | "slow"
    | "no-daemon"
    | "on-hold"
    | "timeout";
  readonly verdict: FileVerdict;
  /** Where the daemon's pass stood at the read. */
  readonly sync: SyncState;
  /** `status <path>...` without `--wait`, whose sync the daemon could not answer gives none. */
  readonly snapshot?: boolean;
  /** A wait's last read found the heartbeat lapsed or a handoff under way. */
  readonly lapsed?: boolean;
  /**
   * Row 011-286 (gh-130 option A): with `lapsed`, that read found the wait's own pass stored and
   * every selected file current, so the lapse holds no verdict.
   */
  readonly lapseCovered?: boolean;
  /** With `focused`: a selected check failed. */
  readonly focusFailed?: boolean;
  /** How many paths select nothing, and how many name a test file Squeal does not run. */
  readonly unmatched: number;
  readonly notRun: number;
  /** Row 011-443: of `unmatched`, how many are pending discovery (`NamedPath.kind`); absent, none. */
  readonly pendingDiscovery?: number;
}

/**
 * Row 011-206 (011 C15): the selection's result word and, without a
 * verdict, the one reason, which the exit code, the JSON and the verdict
 * line all read.
 */
export function selectionResult(read: SelectionRead): SelectionResult {
  return resultOf(read.verdict, {
    outcome: read.outcome,
    passReached: !unsynced(read.sync, read.verdict.revision, read.snapshot),
    ...(read.lapsed === undefined ? {} : { lapsed: read.lapsed }),
    ...(read.lapseCovered === undefined ? {} : { lapseCovered: read.lapseCovered }),
    ...(read.focusFailed === undefined ? {} : { focusFailed: read.focusFailed }),
    unmatched: read.unmatched,
    notRun: read.notRun,
    ...(read.pendingDiscovery === undefined ? {} : { pendingDiscovery: read.pendingDiscovery }),
  });
}

/**
 * Review wave-1, B1: the read came before the daemon's pass over the edits
 * made before it, so a result may predate them; a snapshot's sync the daemon
 * could not answer counts (review of cand/0.1.233, B1), a wait's falls back
 * to its settle time.
 */
export function unsynced(sync: SyncState, revision: number, snapshot = false): boolean {
  // Row 011-331: the status waits' one rule; a wait's timeout is past its settle time.
  return !passReached(sync, revision, !snapshot);
}

/** Why `verdictCode` is `3`, as the clause after "has no verdict: "; `null` when it is not. */
export function noVerdictText(verdict: FileVerdict): string | null {
  const { byClass, revision } = verdict;
  const reason = gapOf(verdict);
  if (reason === "unlisted") {
    return `the runner has not listed the test files of revision ${revision} yet`;
  }
  if (reason === "pending") {
    return `${plural(byClass.pending, "test file")} still pending at revision ${revision}`;
  }
  if (reason === null) return null;
  const missing = byClass.unknown + byClass.stale;
  const parts = [
    ...(byClass.unknown > 0 ? [`${byClass.unknown} unknown`] : []),
    ...(byClass.stale > 0 ? [`${byClass.stale} stale`] : []),
  ];
  return `${plural(missing, "test file")} without a current result at revision ${revision} (${parts.join(", ")})`;
}

/**
 * `no known failures`, or `3 known failures: 2 tests, 1 test file that did
 * not load`: tests and file-level checks named apart (spec 005 D1), a part
 * left out when it is zero.
 */
export function failuresText(failures: CheckCounts): string {
  const total = failures.tests + failures.testFiles + (failures.setups ?? 0);
  if (total === 0) return "no known failures";
  return `${plural(total, "known failure")}: ${checkPartsText(failures, "that did not load")}`;
}

/**
 * Task 001-403: after a verdict line that has none, the test file without a
 * result and why, or the first of several, which status then lists; empty
 * when status names none.
 */
export function gapText(status: StatusResult): string {
  const listed = status.available ? status.unknownTestFiles : undefined;
  const [first] = listed?.files ?? [];
  if (listed === undefined || first === undefined) return "";
  if (listed.total === 1) return `. Without a result: ${unknownFileText(first)}`;
  return `. Without a result: ${listed.total} test files, listed below; the first: ${unknownFileText(first)}`;
}

/**
 * Row 011-73 (spec 011 C6 as amended 2026-10-21): the hold a wait returns
 * with, the worktree's first, when one of `keys`, the rows of the files the
 * wait holds for, is queued; `null` otherwise. No tier starts while on hold,
 * so only the hold's end advances a queued file, and a wait would only spend
 * its deadline. A file running in a tier begun before the hold is waited for.
 * `keys` is read only while the worktree is on hold.
 */
export function holdOfWait(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[] | (() => readonly TestFileKeyRecord[]),
  now: EpochMs,
): StatusHold | null {
  const worktree = store.worktrees.get(worktreeId);
  const [hold] = readHolds(store, worktree, worktreeLiveness(worktree, now), now);
  if (hold === undefined) return null;
  // The rows only while on hold: a poll reads what decides it (C6 as amended, task 011-42).
  const rows = typeof keys === "function" ? keys() : keys;
  return rows.some((row) => row.pending === "queued") ? hold : null;
}
