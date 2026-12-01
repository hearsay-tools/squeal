import { classOf, type FileClass, type StatesTally, tallyOf } from "../state/file-class.js";
import type { CheckCounts } from "../status/checks.js";
import type { KnownState } from "../types/state.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type {
  Answers,
  FileAnswer,
  FileClasses,
  FileVerdict,
  FullReading,
  NamedVerdict,
  NoVerdictReason,
  ReadEnd,
  Reading,
  SelectionResult,
  Verdict,
} from "../types/verdict.js";

/*
 * Row 011-476 (`research/verdict.md`): pure verdict decision over one reading.
 * Imports no store, no clock, no policy and nothing from `node:`.
 */

const DEFAULT_END: ReadEnd = {
  outcome: "settled",
  passReached: true,
  unmatched: 0,
  notRun: 0,
};

/**
 * One test file's class and, when `current` or `stale`, its word (`fail`, else
 * `pass`, else `skip`), from its own test and file checks (`FileStates.checks`).
 */
export function fileAnswer(
  row: TestFileKeyRecord | undefined,
  checks?: StatesTally,
): Pick<FileAnswer, "state" | "verdict"> {
  const state = classOf(row, checks);
  if (state !== "current" && state !== "stale") return { state };
  const verdict = wordOf(checks);
  return verdict === undefined ? { state } : { state, verdict };
}

/**
 * One test file's class from its key row and a list of `KnownState`s at its
 * path; a global setup's state is never a test file's (design decision 3).
 */
export function classFrom(
  row: TestFileKeyRecord | undefined,
  own: readonly KnownState[],
): FileClass {
  return fileAnswer(row, tallyOf(own.filter((s) => s.check.kind !== "setup"))).state;
}

/** `fail` with a failing check, else `pass` with a passing one, else `skip` with a skipped one. */
function wordOf(checks: StatesTally | undefined): NamedVerdict | undefined {
  if (checks === undefined) return undefined;
  for (const verdict of ["fail", "pass", "skip"] as const) {
    if (checks.outcome[verdict] > 0) return verdict;
  }
  return undefined;
}

/** Whether a pending listing or awaited install leaves `reading` without a complete list. */
function unlistedOf(reading: Reading): boolean {
  return (
    (reading.listingPending &&
      (!reading.fixed || reading.whole || reading.closuresMayChange === true)) ||
    reading.awaitingInstall
  );
}

/** Counts of a reading's counted files (excluding `leftOut`) and whether the listing holds it. */
export function countsOf(reading: Reading): FileClasses {
  const byClass: Record<FileClass, number> = { current: 0, pending: 0, stale: 0, unknown: 0 };
  let testFiles = 0;
  for (const file of reading.files) {
    if (file.leftOut === true) continue;
    testFiles++;
    byClass[classOf(file.row, file.checks)]++;
  }
  return {
    revision: reading.revision,
    testFiles,
    byClass,
    unlisted: unlistedOf(reading),
  };
}

/**
 * `untaken`: testFileIds whose asked run the daemon has not taken. Such a file
 * of the reading is `pending` and `asked`, and is counted even when it is left
 * out (the wait holds for it); one that is not among the reading's files is
 * ignored.
 */
export function answersOf(reading: FullReading, untaken?: ReadonlySet<string>): Answers {
  const files: FileAnswer[] = [];
  const byClass: Record<FileClass, number> = { current: 0, pending: 0, stale: 0, unknown: 0 };
  let testFiles = 0;
  for (const file of reading.files) {
    const isUntaken = untaken?.has(file.id) === true;
    const answer: FileAnswer = isUntaken
      ? { testFile: file.testFile, state: "pending", asked: true }
      : { testFile: file.testFile, ...fileAnswer(file.row, file.checks) };
    files.push(answer);
    if (file.leftOut !== true || isUntaken) {
      testFiles++;
      byClass[answer.state]++;
    }
  }
  const failures: CheckCounts =
    reading.failedSetups > 0
      ? {
          tests: reading.failing.tests,
          testFiles: reading.failing.testFiles,
          setups: reading.failedSetups,
        }
      : { tests: reading.failing.tests, testFiles: reading.failing.testFiles };
  const counts: FileVerdict = {
    revision: reading.revision,
    testFiles,
    byClass,
    unlisted: unlistedOf(reading),
    failures,
  };
  return { files, counts, gap: gapOf(counts), setups: reading.failedSetupChecks };
}

/**
 * The whole verdict for a full reading and wait end: each file's answer
 * (including `leftOut`), the counted files' classes and failures, the gap,
 * the result word and the exit code.
 */
export function verdictOf(
  reading: FullReading,
  end: ReadEnd = DEFAULT_END,
  untaken?: ReadonlySet<string>,
): Verdict {
  const answers = answersOf(reading, untaken);
  const result = resultOf(answers.counts, end);
  return { ...answers, result, code: resultCode(result) };
}

/**
 * Row 011-206 (011 C15): the selection's result word and, without a verdict,
 * the one reason from `NoVerdictReason`, in D1's order.
 */
export function resultOf(counts: FileVerdict, end: ReadEnd): SelectionResult {
  const none = (reason: NoVerdictReason) => ({ result: "none", reason }) as const;
  if (end.outcome === "no-daemon") return none("no-daemon");
  if (end.lapsed === true && end.lapseCovered !== true) return none("lapsed");
  if (end.outcome === "on-hold") return none("on-hold");
  if (end.outcome === "slow") return none("paused");
  if (end.outcome === "focused") {
    return end.focusFailed === true ? { result: "fail" } : none("focused");
  }
  if (end.outcome === "unmatched") return none(unmatchedReason(end));
  if (end.outcome === "timeout" && !end.passReached) return none("unsynced");
  const held = gapOf(counts);
  if (held !== null) return none(held);
  // Every file current at a timeout: what is left is a focused run (row 011-146).
  if (end.outcome === "timeout") return none("pending");
  if (failureCount(counts.failures) > 0) return { result: "fail" };
  if (end.notRun > 0) return none("not-run");
  if (end.unmatched > 0) return none("unmatched");
  return { result: "pass" };
}

/**
 * A read whose paths select nothing: a test file Squeal does not run, else
 * row 011-443's listing not done, else D2's path that selects nothing.
 */
function unmatchedReason(end: ReadEnd): NoVerdictReason {
  if (end.notRun > 0) return "not-run";
  return (end.pendingDiscovery ?? 0) > 0 ? "unlisted" : "unmatched";
}

/** The class that leaves `counts`'s files without a verdict, by D1's order; `null` when every file is current. */
export function gapOf(counts: FileClasses): Verdict["gap"] {
  if (counts.unlisted) return "unlisted";
  if (counts.byClass.pending > 0) return "pending";
  return counts.byClass.current < counts.testFiles ? "not-current" : null;
}

/**
 * Spec 005 D1: `0` when every file has a current result and none fails, `1`
 * with known failures among current results, `3` when Squeal cannot say.
 */
export function codeOf(counts: FileVerdict): 0 | 1 | 3 {
  if (gapOf(counts) !== null) return 3;
  return failureCount(counts.failures) > 0 ? 1 : 0;
}

/** Spec 005 D1's exit code for a result word. */
export function resultCode(result: SelectionResult): 0 | 1 | 3 {
  return result.result === "pass" ? 0 : result.result === "fail" ? 1 : 3;
}

function failureCount(failures: CheckCounts): number {
  return failures.tests + failures.testFiles + (failures.setups ?? 0);
}
