import type { FileClass, StatesTally, WorktreeStates } from "../state/file-class.js";
import type { CheckCounts } from "../status/checks.js";
import type { CheckId } from "./check.js";
import type { RevisionNumber } from "./common.js";
import type { TestFileRef } from "./keys.js";
import type { SlowSlotHolders, StatusHold } from "./standing.js";
import type { StatusHeader } from "./status.js";
import type { RunRecord, TestFileKeyRecord } from "./store-records.js";

/**
 * How a set of test files stands at the worktree's current revision: how
 * many have a current result and how many do not and why, which is what
 * decides whether a wait on them ends (task 011-42).
 */
export interface FileClasses {
  readonly revision: RevisionNumber;
  readonly testFiles: number;
  readonly byClass: Readonly<Record<FileClass, number>>;
  /**
   * The runner has not listed the revision's test files yet (`runnerPartPending`), or an
   * install is awaited. Row 011-398 (gh-232): a listing does not count for a fixed set of
   * named files (`fixedSelection`) unless it may change their closures (review 0.1.567 B1,
   * `listingMayChangeClosures`).
   */
  readonly unlisted: boolean;
}

/** What the store says of a set of test files (spec 005 D1): their classes and the known failures among them. */
export interface FileVerdict extends FileClasses {
  readonly failures: CheckCounts;
}

/** A selected file's outcome, when it is `current` or `stale` (the last one stored). */
export type NamedVerdict = "pass" | "fail" | "skip";

/**
 * Row 011-206 (gh-88, gh-84, gh-83; 011 C15): a selection's result word,
 * which its exit code says as 0, 1 or 3 (`resultCode`).
 */
export type SelectionWord = "pass" | "fail" | "none";

/**
 * Row 011-206: why a selection has no verdict, the one gate or class that
 * holds it, from this closed list. `no-daemon`, no daemon validates the
 * worktree; `lapsed`, a wait's last read found the heartbeat lapsed or a
 * handoff under way, short of its own pass stored with every selected file
 * current (row 011-286); `on-hold`, a selected file queued while the worktree is
 * on hold; `paused`, every selected file is slow and waits for a pause or
 * `run --slow`; `focused`, a `--check` answer with no failed check, not the
 * file's verdict; `unsynced`, the daemon's pass over the edits made before
 * the read is not stored at the results' revision; `unlisted`, the runner
 * has not listed the revision's test files; `pending`, a selected file, or
 * a focused run, is still pending; `not-current`, a selected file is stale
 * or unknown; `not-run`, a named path is a test file Squeal does not run;
 * `unmatched`, a path selects no test file.
 */
export type NoVerdictReason =
  | "no-daemon"
  | "lapsed"
  | "on-hold"
  | "paused"
  | "focused"
  | "unsynced"
  | "unlisted"
  | "pending"
  | "not-current"
  | "not-run"
  | "unmatched";

export type SelectionResult =
  | { readonly result: "pass" | "fail" }
  | { readonly result: "none"; readonly reason: NoVerdictReason };

/** What a caller already read of the worktree in its read transaction (row 011-29). */
export interface WorktreeReads {
  /** Its known states counted (spec 025 D11, row 025-11): never a `KnownState` per check. */
  readonly states: WorktreeStates;
  readonly keys: readonly TestFileKeyRecord[];
  readonly header: StatusHeader;
  /** The live daemon's open runs, `openRunsOf`'s. */
  readonly runs: readonly RunRecord[];
  /** `slowSlotOf`'s, `null` when it found none; read when a slow file needs it, absent. */
  readonly slowSlot?: SlowSlotHolders | null;
  /** `readHolds`'s; read here when absent (row 011-73). */
  readonly holds?: readonly StatusHold[];
}

/** One test file's class and word (row 011-476). */
export interface FileAnswer {
  readonly testFile: TestFileRef;
  readonly state: FileClass;
  /** Present with `current` or `stale`, when a check of the file has a known outcome. */
  readonly verdict?: NamedVerdict;
  /** Pending on its own request, not yet taken: no verdict word (row 011-477). */
  readonly asked?: true;
}

/** The files' answers and the set's counts: what a read gives before the wait's end is known. */
export interface Answers {
  readonly files: readonly FileAnswer[];
  readonly counts: FileVerdict;
  readonly gap: Verdict["gap"];
  /** Failed global setups that count for this set, in `notable`'s order (row 011-479). */
  readonly setups: readonly CheckId[];
}

/** What one read observed for a single test file (row 011-476). */
export interface FileRead {
  /** Its `testFileId`. */
  readonly id: string;
  readonly testFile: TestFileRef;
  /** `undefined`: the worktree does not list this file. */
  readonly row: TestFileKeyRecord | undefined;
  /** `FileStates.checks`: the file's own test and file checks, never a global setup's. */
  readonly checks: StatesTally | undefined;
  /** Answered in `files`, not counted in `counts` (a slow file left for a pause). */
  readonly leftOut?: true;
}

/** What one read found for a set of test files (row 011-476). */
export interface Reading {
  readonly revision: RevisionNumber;
  /** `header.runnerPartPending === true`. */
  readonly listingPending: boolean;
  /** `header.awaitingInstall === true`. */
  readonly awaitingInstall: boolean;
  /** Every listed file (`files` was `null`). */
  readonly whole: boolean;
  readonly fixed: boolean;
  /** Read only when the listing is pending, the set is fixed and not whole. */
  readonly closuresMayChange?: boolean;
  /** Unique by `testFileId`, in the caller's order (whole: the key rows' order). */
  readonly files: readonly FileRead[];
}

/** A reading with the failures needed for a full verdict (row 011-476). */
export interface FullReading extends Reading {
  /** Failing test and file-level states at the counted files' paths, counted. */
  readonly failing: { readonly tests: number; readonly testFiles: number };
  /** Failed global setups that count for this set (the counted files' projects; any project when whole). */
  readonly failedSetups: number;
  /** The checks behind `failedSetups`, in `notable`'s order (row 011-479). */
  readonly failedSetupChecks: readonly CheckId[];
}

/** What the wait knows at the read that no store row holds (row 011-476). */
export interface ReadEnd {
  readonly outcome:
    | "settled"
    | "focused"
    | "unmatched"
    | "slow"
    | "no-daemon"
    | "on-hold"
    | "timeout";
  /** Read only at `"timeout"`. */
  readonly passReached: boolean;
  readonly lapsed?: boolean;
  readonly lapseCovered?: boolean;
  readonly focusFailed?: boolean;
  readonly unmatched: number;
  readonly notRun: number;
  readonly pendingDiscovery?: number;
}

/** The whole answer for a set of test files at one read (row 011-476). */
export interface Verdict {
  /** Every file of the reading, `leftOut` included. */
  readonly files: readonly FileAnswer[];
  /** The files not `leftOut`. */
  readonly counts: FileVerdict;
  readonly gap: "unlisted" | "pending" | "not-current" | null;
  /** Failed global setups that count for this set, in `notable`'s order (row 011-479). */
  readonly setups: readonly CheckId[];
  readonly result: SelectionResult;
  readonly code: 0 | 1 | 3;
}
