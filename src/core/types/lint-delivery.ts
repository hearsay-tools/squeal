import type { EpochMs, RelativePath, RevisionNumber } from "./common.js";
import type { FileHash } from "./keys.js";
import type { LintFinding, LintOutcome, LintTool, LintTransitionKind } from "./lint.js";

/*
 * Spec 017 D8: what a delivery, a registration, status and `squeal lint`
 * say about lint checks. Each is absent while `lint.enabled` is off, so
 * every payload is then the one the release before sent (goal 1). A file
 * that is `pending`, `unknown` or stale is never told as a `PASS`.
 */

/** Spec 017 D8, after 015 D6: at most this many lint changes are told in full in one delivery. */
export const LINT_LISTED_MAX = 5;

/** One lint change told in full: from what the consumer was told to the file's state now. */
export interface LintNewsEntry {
  readonly path: RelativePath;
  /** D11: the tool, for a check that is not ESLint's; absent for ESLint, so its news reads as before. */
  readonly tool?: Exclude<LintTool, "eslint">;
  readonly kind: LintTransitionKind;
  /** The file's findings now; 0 for a pass or a removed file; `null` when its result is not stored. */
  readonly findings: number | null;
  /** Evidence only (D2): what the consumer's own edits added and removed, by rule and message. */
  readonly added: readonly LintFinding[];
  readonly removed: readonly LintFinding[];
  /** The revision of the file's last transition. */
  readonly revision: RevisionNumber;
  /** A FAIL whose key moved since it was linted (D5): its findings are the last known, linted again when idle. */
  readonly stale?: true;
}

/** Spec 017 D8: a first lint of every file, or a config, plugin or ESLint change's, ended. */
export interface LintSummary {
  readonly reason: "first" | "config";
  /** The revision the keying ran at. */
  readonly revision: RevisionNumber;
  /** Files with findings now, not stale. */
  readonly failing: number;
  readonly stale: number;
}

/** Spec 017 D8: the lint part of a delivery; absent when there is none. */
export interface LintNews {
  readonly v: 1;
  /** At most `LINT_LISTED_MAX`: failures first, then passes, then removed files. */
  readonly entries: readonly LintNewsEntry[];
  /** The changes past `entries`: `and N more lint changes`. */
  readonly more: number;
  /** Once the keying's files are linted; the consumer's view is seeded again by count. */
  readonly summary?: LintSummary;
  /** D9: why keying fails, as a config that does not load; told when it starts or changes. */
  readonly failed?: string;
  /** D9: why lint is off; told when it starts or changes. */
  readonly off?: string;
}

/** While a first or config keying's files lint: the files linted and the files with a lint state. */
export interface LintProgress {
  readonly done: number;
  readonly total: number;
  /**
   * Row 017-33 (gh-238, D7, D9): the pool refuses the parts' background
   * lease, so linting waits for CPU; absent when it does not.
   */
  readonly cpuWait?: LintCpuWait;
}

/**
 * Row 017-33: lint's wait for the background CPU limit (spec 021 D18), as
 * the pool read it at the last refusal: since when, the busy CPUs it
 * counted (`null` when it read none) and the limit they must fall below.
 * Row 017-37: `cause` says what refused it; only `ceiling` is a wait for
 * CPU, and only then do surfaces tell the busy CPUs and the limit.
 */
export interface LintCpuWait {
  readonly since: EpochMs;
  readonly busy: number | null;
  readonly limit: number;
  readonly cause: LintWaitCause;
}

/**
 * Row 017-37 (gh-238, research/lint-gate-stall.md F3): what refused lint's
 * background lease. `ceiling`: the busy CPUs reached the limit. `share`:
 * this worktree's share of the worker pool is taken, by its own background
 * tests or by other worktrees. `queue`: the pool's free workers are held or
 * kept for worktrees that waited longer.
 */
export type LintWaitCause = "ceiling" | "share" | "queue";

/** Why the surfaces cannot say more; each absent when it does not hold. */
export interface LintReasons {
  /** D9: lint is off, as no ESLint or ESLint 8, or the worker failed 3 times; with two tools, both are. */
  readonly off?: string;
  /**
   * D11: why each other tool is off, beside `off` or while another tool
   * lints. A tool not installed is not listed while another tool lints.
   */
  readonly toolsOff?: readonly string[];
  /** D9: the last keying failed, as a config that does not load. */
  readonly failed?: string;
  /** The lint store cannot be read: a newer schema or a damaged file. */
  readonly unreadable?: string;
}

/** Spec 017 D8: the registration's line; `Registration.lint`. */
export interface LintRegistration extends LintReasons {
  readonly v: 1;
  /** Files with findings now, not stale. */
  readonly failing: number;
  readonly stale: number;
  readonly linting?: LintProgress;
}

/** The files `unknown` for one reason (D9). */
export interface LintUnknownReason {
  readonly reason: string;
  readonly files: number;
}

/**
 * Spec 017 D8: `StatusSnapshot.lint`. The counts are of files and apart:
 * `failing`, `pending`, `stale` and `unknown` never hold one file twice,
 * and the rest of `files` pass.
 */
/** Row 019-47: a lint group at `manual` and how many of its pending checks wait for its run. */
export interface LintAwaitingRun {
  readonly group: string;
  readonly checks: number;
}

export interface LintStatus extends LintReasons {
  readonly v: 1;
  /** Files with a lint state. */
  readonly files: number;
  /** Files with findings at their current key. */
  readonly failing: number;
  /** Of those, the files that went to `fail` in the session's own revisions (D8 Blocking). */
  readonly sinceRegistration: number;
  /** Whose registration `sinceRegistration` counts from; `null` names none, so it is 0. */
  readonly since: "session" | "oldest" | null;
  readonly pending: number;
  /**
   * Row 019-45: of `pending`, the checks that wait for the agent to pause, a
   * lint group at `pause` or `stop` holding them (spec 019 D1); absent with none.
   */
  readonly awaitingPause?: number;
  /**
   * Row 019-47: of `pending`, the checks that wait for `squeal run <group>`,
   * a lint group at `manual` holding them (spec 019 D1), by group; absent with none.
   */
  readonly awaitingRun?: readonly LintAwaitingRun[];
  /** Whole-program files whose key moved (D5), their last outcome kept. */
  readonly stale: number;
  readonly unknown: number;
  /** The unknown files by reason, the most first. */
  readonly reasons: readonly LintUnknownReason[];
  readonly linting?: LintProgress;
}

/** One file as `squeal lint` shows it. */
export interface LintFileDetail {
  readonly path: RelativePath;
  /** D11: the tool, for a check that is not ESLint's; absent for ESLint. */
  readonly tool?: Exclude<LintTool, "eslint">;
  readonly outcome: LintOutcome;
  readonly stale: boolean;
  /** The last judged result's findings, in ESLint's order; `null` when its result is not stored. */
  readonly findings: readonly LintFinding[] | null;
  /** The revision that result was linted at; `null` before the first. */
  readonly revision: RevisionNumber | null;
  /**
   * The file's bytes that result was linted at; `null` before the first. A
   * caller that finds other bytes on disk shows the result as not current.
   */
  readonly blob: FileHash | null;
  /** Why the file is `unknown` (D9); `null` otherwise. */
  readonly reason: string | null;
}

/**
 * Spec 017 D8: `squeal lint [<path>...]`, read from the store with no
 * daemon. A path asked for names a file or a folder: a folder holds the
 * files below it, at a `/` boundary.
 */
export interface LintDetails extends LintReasons {
  readonly v: 1;
  /** With no path, every file with findings, newest first; with paths, each file they hold that has a state. */
  readonly files: readonly LintFileDetail[];
  /** Paths asked for that hold no file with a lint state, once a keying has run: ESLint or the policy does not lint them. */
  readonly notLinted: readonly RelativePath[];
  /** Paths asked for that hold no file with a state while no keying has run: not known yet. */
  readonly waiting: readonly RelativePath[];
  /** Over the worktree: files not linted at their bytes yet, stale and unknown. */
  readonly pending: number;
  readonly stale: number;
  readonly unknown: number;
  /**
   * Row 017-40: over the worktree, the first `UNKNOWN_FILES_LISTED` checks
   * that read unknown, by path, so a user can name them in `lint.exclude`;
   * `unknown` counts them all.
   */
  readonly unknownFiles: readonly LintUnknownFile[];
  readonly linting?: LintProgress;
}

/** Row 017-40: how many unknown checks `LintDetails.unknownFiles` lists at most. */
export const UNKNOWN_FILES_LISTED = 20;

/** Row 017-40: one check `squeal lint` lists as unknown, and why. */
export interface LintUnknownFile {
  readonly path: RelativePath;
  /** D11: the tool, for a check that is not ESLint's; absent for ESLint. */
  readonly tool?: Exclude<LintTool, "eslint">;
  /** Why it is unknown (D9); `null` with no reason recorded. */
  readonly reason: string | null;
}

/**
 * One file `squeal lint --changed` lists. `kind`, `added`, `removed` and
 * `revision` are historical evidence. The remaining result fields describe
 * its state now, independently: even equal revisions do not identify results.
 */
export interface LintChangedEntry {
  readonly path: RelativePath;
  /** D11: the tool, for a check that is not ESLint's; absent for ESLint. */
  readonly tool?: Exclude<LintTool, "eslint">;
  readonly kind: LintTransitionKind;
  readonly added: readonly LintFinding[];
  readonly removed: readonly LintFinding[];
  readonly revision: RevisionNumber;
  /** `null` when the file has no state now: it is gone or not linted. */
  readonly outcome: LintOutcome | null;
  readonly stale: boolean;
  /** The findings now; `null` when none is stored or the file has no state. */
  readonly findings: number | null;
  /** The bytes its state was last judged at; `null` when it has no judged state. */
  readonly blob: FileHash | null;
  /**
   * The revision its state was last judged at; `null` when it has no judged
   * state. This is provenance, not result identity: a config input can
   * change the judged result without a revision or a transition (D2).
   */
  readonly judgedAt: RevisionNumber | null;
  readonly reason: string | null;
}

/** Spec 017 D8: `squeal lint --changed`, the files whose last change is the session's own; paths as `LintDetails`'. */
export interface LintChanged extends LintReasons {
  readonly v: 1;
  readonly since: "session" | "oldest" | null;
  /** Newest first. */
  readonly entries: readonly LintChangedEntry[];
}

/** One file Stop counts with `lint.blocking` (D8). */
export interface LintStopFile {
  readonly path: RelativePath;
  /** D11: the tool, for a check that is not ESLint's; absent for ESLint. */
  readonly tool?: Exclude<LintTool, "eslint">;
  readonly findings: number | null;
  /** The revision of its transition to `fail`. */
  readonly revision: RevisionNumber;
}

/**
 * Spec 017 D8 Blocking: what Stop's completion check counts with
 * `lint.blocking` on. Only a file failing at its current key that went to
 * `fail` in the consumer's own revisions counts; one failing before, or
 * not linted at its bytes, never does.
 */
export interface LintStopEvidence {
  readonly v: 1;
  readonly files: readonly LintStopFile[];
  /** Over the worktree, files whose outcome now is not known: none of them is counted. */
  readonly notCurrent: {
    readonly pending: number;
    readonly stale: number;
    readonly unknown: number;
  };
}

/**
 * Row 017-37 (gh-238): why a named path's check has no lint verdict yet.
 * `linting`: the pass lints it as an edit's part, outside the background
 * limit. `backlog`: it waits in a first or config keying's backlog, under
 * the background lease. `held`: a lint group holds it for a commit, the
 * agent's pause or `squeal run <group>`. `stale`: a whole-program file that
 * lints again once the agent is idle (D5). `keying` (review 0.1.666 B1):
 * its tool's pass has not keyed the wait's revision, or its saved result
 * is of other bytes than the file's now. A named wait waits for `linting`,
 * `backlog` and `keying` checks only: nothing lints the others during it.
 */
export type NamedLintWait = "linting" | "backlog" | "held" | "stale" | "keying";

/** Row 017-37: one named path's check of one tool, as the lint store has it. */
export interface NamedLintFile {
  readonly path: RelativePath;
  readonly tool: LintTool;
  /** A stale check reads `pending`: its outcome is an old one (review 0.1.398 B1). */
  readonly outcome: "pass" | "fail" | "pending" | "unknown";
  /** Why it has no verdict: with `pending` (its wait in words) and `unknown` (D9's reason). */
  readonly reason?: string;
  /** With `pending`: what it waits for. */
  readonly waits?: NamedLintWait;
  /** With `waits: "backlog"`: the pool refuses the backlog's lease (rows 017-33, 017-37). */
  readonly cpuWait?: LintCpuWait;
  /** With `fail`: its findings; absent when the result is no longer stored. */
  readonly findings?: number;
}

/**
 * Row 017-37 (gh-238): the lint of the paths a named wait names (`squeal
 * status --wait <ms> <path>...`), apart from the repository's count. Each
 * count is of checks, a path per tool: `done` have a verdict, of which
 * `failing` fail; `pending` wait to lint; `unknown` cannot be linted (D9).
 */
export interface NamedLint {
  readonly done: number;
  readonly pending: number;
  readonly failing: number;
  readonly unknown: number;
  /** Each named path's checks, by path then tool. */
  readonly files: readonly NamedLintFile[];
  /**
   * Review 0.1.666 B1: why the lint store could not be read, as busy,
   * damaged or not made yet; the counts are then 0 and `files` empty.
   */
  readonly unavailable?: string;
}
