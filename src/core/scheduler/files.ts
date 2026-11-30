import { testFileId } from "../keys/reverse-index.js";
import type { CheckId } from "../types/check.js";
import type { EpochMs, RevisionNumber } from "../types/common.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { NotRunReason } from "../types/not-run.js";
import type { PendingPhase, Validity } from "../types/state.js";
import type { ResultRecord } from "../types/store-records.js";

/** What the scheduler knows about one test file of its worktree. */
export interface FileState {
  readonly ref: TestFileRef;
  readonly id: string;
  /** Key at the current revision; `null` while unkeyed (no environment, untracked path). */
  key: CheckKey | null;
  /**
   * The earliest revision whose change moved the key with no result since
   * (`SettleOptions.keyedAt`), which the store's re-key records keep
   * open (`recordRekeyed`, `recordMoves`), so `status --wait` holds for the
   * files its window's edits re-keyed (task 001-186) until they have one; a
   * later move keeps it, and a result or `unknown` at `key` clears it (task
   * 001-194). `null` when only the baseline, a backlog or a run moved it
   * since.
   */
  keyedAt: RevisionNumber | null;
  /** Key of the results last applied for this worktree; `null` when there are none. */
  resultKey: CheckKey | null;
  /**
   * How many times results were applied for this worktree (`applyResults`):
   * a yield's mark ends at the next one, not at `resultKey` alone, since a
   * forced file is cut while it already has a result at its key (row 011-51,
   * review `reviews/0.1.237.md`).
   */
  resultsApplied: number;
  /** Checks of those results: what the state sink knows for this file. */
  checks: CheckId[];
  /** Whether any of those results is a `fail`. D5 runs these first. */
  failing: boolean;
  /**
   * Last known run time: `durationOf` the results last applied, from this
   * worktree's run or a lookup hit; the file-level check carries the whole
   * file (`recordsForFile`, row 013-03). `null` when unknown.
   * D5 step 4 runs the shortest first within a class.
   */
  durationMs: number | null;
  phase: PendingPhase | null;
  /**
   * Row 011-325 (review 0.1.478, B1): when `phase` last became `null`, on
   * the scheduler's clock; `null` while it has not in this ledger. Memory
   * only: a request's covered-files record is kept 10 minutes after its
   * files' last exit (`recordCovered`, its only reader).
   */
  leftPendingAt: EpochMs | null;
  /** Key of the tier in flight that holds this file. */
  runningKey: CheckKey | null;
  /**
   * Key a run crashed or timed out at (D12). The file is not queued again at
   * this key, so a crashing file cannot loop; any change to its key, or an
   * explicit `run --all`, queues it again.
   */
  unknownKey: CheckKey | null;
  /**
   * The not-run reason the run at `unknownKey` recorded (review 0.1.637 B2,
   * row 026-73): the complete source `Scheduler.requeueUnknown` matches,
   * where the stored sample is capped. `null` when the run started, timed
   * out, or carried no not-run reason. Set and cleared with `unknownKey`
   * (`clearUnknown`).
   */
  unknownNotRun: NotRunReason | null;
  /**
   * Consecutive tiers whose results the stability check discarded at a key
   * that did not move (review S5).
   */
  discards: number;
  /**
   * Key whose new failure was re-run (task 001-171): a failure is re-run
   * once per key, never in a loop.
   */
  rerunKey: CheckKey | null;
  /**
   * The re-run queued at `rerunKey` has not landed yet (review wave 13i,
   * S1): kept in `meta` with it (`writeReruns`), so a restarted daemon
   * queues it again, and dropped when the file's key moves first.
   */
  rerunPending: boolean;
  /**
   * The key at which this daemon claimed and queued the agent's retry
   * (001-368); `null` when none. Its run's result ends the shared request.
   */
  retryKey: CheckKey | null;
  /**
   * Why the file is `unknown` because a runner call it needs failed (spec 001
   * D5: "A runner call that fails is a state, never a skip"). It is not run
   * until the runner recovers; `null` otherwise.
   */
  blocked: string | null;
  /**
   * The not-run reason of the planning failure that set `blocked`, when it
   * was a `NotRunError` (row 026-73); `null` otherwise. Cleared with
   * `blocked` (`clearBlocked`).
   */
  blockedNotRun: NotRunReason | null;
  /**
   * The most files a tier that takes this file may hold, after a timed-out
   * tier left it incomplete (task 001-179): half the files it left so, down
   * to one; `null` when no timeout split it. Cleared when its results land.
   */
  tierCap: number | null;
}

/** Ends a file's `unknown` mark: its key and not-run reason go together (review 0.1.637 B2, row 026-73). */
export function clearUnknown(file: FileState): void {
  file.unknownKey = null;
  file.unknownNotRun = null;
}

/** Ends a file's `blocked` mark: its text and not-run reason go together (row 026-73). */
export function clearBlocked(file: FileState): void {
  file.blocked = null;
  file.blockedNotRun = null;
}

export function newFileState(ref: TestFileRef): FileState {
  return {
    ref,
    id: testFileId(ref),
    key: null,
    keyedAt: null,
    resultKey: null,
    resultsApplied: 0,
    checks: [],
    failing: false,
    durationMs: null,
    phase: null,
    leftPendingAt: null,
    runningKey: null,
    unknownKey: null,
    unknownNotRun: null,
    discards: 0,
    rerunKey: null,
    rerunPending: false,
    retryKey: null,
    blocked: null,
    blockedNotRun: null,
    tierCap: null,
  };
}
/**
 * Task 001-194: `revision`'s change moved the file's key. The earliest
 * revision with no result since stays, so a later move, an edit's or a
 * growth's, never takes the file out of a wait that holds the earlier one.
 */
export function noteKeyedAt(file: FileState, revision: RevisionNumber): void {
  file.keyedAt = file.keyedAt === null ? revision : Math.min(file.keyedAt, revision);
}

/** The file has a result, or is `unknown`, at its key: it holds no wait (task 001-194). */
export function clearKeyedAt(file: FileState): void {
  file.keyedAt = null;
}

/**
 * Validity of a test file's checks at the current revision. Every check of a
 * file shares it, because they share the file's key.
 *
 * Spec 001 D5: "A stored result is **current** for a check in a worktree at a
 * revision when its key equals the key computed for that check at that
 * revision. Otherwise the check is **stale** (an older result exists under
 * another key) or **unknown** (no result at all). **Pending** means a run that
 * will produce a result for the current key is queued or running." Pending
 * wins over the other classes (`Validity`). D12: a crash or timeout makes the
 * file's checks `unknown` at this revision. D5: "An unkeyed or `unknown` file
 * is always work to do", and a runner failure makes a file `unknown`.
 */
export function classify(file: FileState): Validity {
  if (file.phase !== null) return "pending";
  if (file.key === null || file.blocked !== null) return "unknown";
  if (file.unknownKey === file.key) return "unknown";
  if (file.resultKey === file.key) return "current";
  return file.resultKey === null ? "unknown" : "stale";
}

/** Map key of a check. NUL cannot occur in a project name, path or test name. */
export function checkId(check: CheckId): string {
  const name = check.kind === "test" ? check.fullName : "";
  return `${check.kind}\0${check.project}\0${check.testPath}\0${name}`;
}

/**
 * A file's run time from its results; `null` without results. The
 * file-level check holds the whole file (row 013-03); one an older daemon
 * stored holds only the time outside its tests, so the file reads at least
 * the sum of its tests.
 */
export function durationOf(results: readonly ResultRecord[]): number | null {
  if (results.length === 0) return null;
  let fileMs = 0;
  let testsMs = 0;
  for (const result of results) {
    if (result.check.kind === "file") fileMs = Math.max(fileMs, result.durationMs);
    else testsMs += result.durationMs;
  }
  return Math.max(fileMs, testsMs);
}
