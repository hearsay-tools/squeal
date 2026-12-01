import { readPolicy } from "../daemon/policy.js";
import { testFileId } from "../keys/reverse-index.js";
import { storedNotRun } from "../not-run.js";
import { covers, readRefined } from "../scheduler/refined.js";
import { readUnknownFiles } from "../scheduler/unknown-files.js";
import { testFileKeyOf } from "../state/derive.js";
import { NO_STATES, type WorktreeStates } from "../state/file-class.js";
import { SUMMARY_MAX_CHARS } from "../state/fingerprint.js";
import { cap, plural, testFileText } from "../text.js";
import type { AbsolutePath, EpochMs, RevisionNumber, WorktreeId } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import type { KnownState } from "../types/state.js";
import type {
  StatusSnapshot,
  UnknownCause,
  UnknownTestFile,
  UnknownTestFiles,
} from "../types/status.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord, UnknownRun } from "../types/store-records.js";
import { claimantOf } from "./open-runs.js";
import { dormantNotRun, readRemoteFacts } from "./remote-status.js";
import { once } from "./standing-facts.js";

/*
 * Task 001-403: the test files with no result at their current key and none
 * on the way, each named with why, so a checkpoint that ended `abandoned`
 * and status's `unknown` count point at the file to fix (spec 001 D5, D7).
 */

/** The most files a snapshot lists; `total` counts the rest. */
export const UNKNOWN_FILES_LISTED = 20;

/** The files the verdict (`verdictOf`) counts `unknown`, path order, with the reason kept for each. */
export function unknownTestFilesOf(
  store: Store,
  worktreeId: WorktreeId,
  states: WorktreeStates,
  keys: readonly TestFileKeyRecord[],
  root?: AbsolutePath,
  now: EpochMs = Date.now(),
): { unknownTestFiles?: UnknownTestFiles } {
  const tally = (row: TestFileKeyRecord) =>
    states.files.get(testFileId(row.testFile))?.all ?? NO_STATES;
  const unknown = keys.filter((row) => {
    const own = tally(row);
    if ((row.key !== null && row.pending !== null) || own.validity.pending > 0) return false;
    return row.key === null || own.count === 0 || own.validity.unknown > 0;
  });
  if (unknown.length === 0) return {};
  // An unknown check's reason and a failed global setup are notable states.
  const notable = checksByFile(states.notable);
  const reasons = unknownReasons(store, worktreeId, states.notable, root, now);
  const files = unknown
    .sort((a, b) => testFileId(a.testFile).localeCompare(testFileId(b.testFile)))
    .slice(0, UNKNOWN_FILES_LISTED)
    .map((row) =>
      reasons.ofCounted(row, tally(row).count, notable.get(testFileId(row.testFile)) ?? []),
    );
  return { unknownTestFiles: { total: unknown.length, files } };
}

/** Each test file's known states, by `testFileId`. */
export function checksByFile(states: readonly KnownState[]): Map<string, KnownState[]> {
  const checks = new Map<string, KnownState[]>();
  for (const state of states) {
    const id = testFileKeyOf(state.check);
    const own = checks.get(id);
    if (own === undefined) checks.set(id, [state]);
    else own.push(state);
  }
  return checks;
}

/** Why a file is `unknown`, for one worktree's read (`unknownReasons`). */
export interface UnknownReasons {
  of(row: TestFileKeyRecord, own: readonly KnownState[]): UnknownTestFile;
  /**
   * `of` from how many states the file has (`count`) and those of them that
   * are notable (`WorktreeStates.notable`), which hold every unknown one.
   */
  ofCounted(row: TestFileKeyRecord, count: number, notable: readonly KnownState[]): UnknownTestFile;
}

/**
 * Why each `unknown` file has no result, from what the store keeps (011 C15,
 * issue 24): the reason recorded at its key (001-403), an unknown check's
 * reason, a key that could not be computed, its project's failed global
 * setup, another worktree's run of its key, or a key that never had a
 * result, nothing queued for it (and why, under a lookup-only baseline).
 * `reason` is `null`, "no reason was kept", only when an unknown check kept
 * none and no record names one; the record keeps 256 files.
 */
export function unknownReasons(
  store: Store,
  worktreeId: WorktreeId,
  states: readonly KnownState[],
  root: AbsolutePath | undefined,
  now: EpochMs,
): UnknownReasons {
  const recorded = readUnknownFiles(store, worktreeId);
  // Row 026-74 (decision 8): past the 256-file sample, read the file's unknown-run record lazily.
  const unknownRuns = once(() => {
    const byFile = new Map<string, UnknownRun>();
    for (const run of store.failures.unknownRuns(worktreeId)) {
      byFile.set(testFileId(run.testFile), run);
    }
    return byFile;
  });
  const setups = new Set(
    states
      .filter((s) => s.check.kind === "setup" && s.outcome === "fail")
      .map((s) => s.check.project),
  );
  // Row 011-443: the last listed revision and the latest, read once a file needs them.
  const refined = once(() => readRefined(store, worktreeId));
  const latest = once(() => store.revisions.latest(worktreeId)?.number ?? 0);
  const pendingListing = () => !covers(refined(), latest());
  // Spec 026 D29.3 (row 026-70): a dormant remote is why a keyed file was not run.
  const dormant = once(() => dormantNotRun(readRemoteFacts(store, worktreeId)));
  let lookupOnly: boolean | undefined;
  const isLookupOnly = () => {
    lookupOnly ??= root !== undefined && readPolicy(root).baseline.onStart === "lookup-only";
    return lookupOnly;
  };
  const reason = (
    row: TestFileKeyRecord,
    count: number,
    own: readonly KnownState[],
  ): { reason: string | null; cause?: UnknownCause; notRun?: NotRunReason } => {
    const summary = own.find((s) => s.validity === "unknown")?.summary ?? null;
    if (summary !== null) {
      const run = unknownRuns().get(testFileId(row.testFile));
      // The file's unknown-run record, when it is this summary's; else the summary of an older release.
      const notRun = storedNotRun(
        run !== undefined && run.reason === summary ? run.notRun : undefined,
        summary,
      );
      return { reason: summary, ...(notRun === undefined ? {} : { notRun }) };
    }
    if (row.key === null) {
      return {
        reason:
          "no key: its project's environment or closure is not known (a runner call failed), or a closure path is untracked",
        cause: "runner",
      };
    }
    if (setups.has(row.testFile.project)) {
      return { reason: "its project's global setup failed", cause: "setup" };
    }
    const claimant = claimantOf(store, worktreeId, row.testFile, row.key, now);
    if (claimant !== null)
      return { reason: `${claimant.worktree.root}'s daemon is running its key` };
    if (count > 0) return { reason: null };
    // Row 011-443 (gh-142): keyed after the last listing, which queues it.
    // Review 0.1.677 S1: the revision that keyed it, which may precede the listing target.
    if (pendingListing() && keyedUnlisted(row, refined(), count)) {
      const queues =
        row.revision === latest() ? "its listing" : `the listing of revision ${latest()}`;
      return {
        reason: `revision ${row.revision}, which keys it, is not listed yet; ${queues} queues it`,
      };
    }
    const asleep = dormant();
    if (asleep !== null) return { reason: asleep, cause: "never-run" };
    return {
      reason: isLookupOnly()
        ? "never run at this key: the baseline is lookup-only, so nothing queued it"
        : "never run at this key, and nothing queued it",
      cause: "never-run",
    };
  };
  const ofCounted = (
    row: TestFileKeyRecord,
    count: number,
    own: readonly KnownState[],
  ): UnknownTestFile => {
    const entry = recorded.get(testFileId(row.testFile));
    if (entry !== undefined && entry.key === row.key) {
      const { ran, reason, samples, cause, notRun } = entry;
      return {
        testFile: row.testFile,
        ran,
        reason,
        samples,
        ...(cause === undefined ? {} : { cause }),
        ...(notRun == null ? {} : { notRun }),
      };
    }
    return { testFile: row.testFile, ran: false, samples: [], ...reason(row, count, own) };
  };
  return { of: (row, own) => ofCounted(row, own.length, own), ofCounted };
}

/** Status's lines naming each unknown test file and why; none when there are none. */
export function unknownFilesLines(s: StatusSnapshot): string[] {
  const listed = s.unknownTestFiles;
  if (listed === undefined) return [];
  const more = listed.total - listed.files.length;
  return [
    `Test files without a result: ${listed.total} (nothing current at their inputs, none queued)`,
    ...listed.files.map((f) => `  ${unknownFileText(f)}`),
    ...(more > 0 ? [`  and ${plural(more, "more test file")}`] : []),
  ];
}

/**
 * "src/a.test.ts: ran, nothing recorded: 3 runs in a row read paths no
 * earlier run had read (paths: x, y)", or "…: no result: timed out
 * after 600 s". The project, when there is one, leads the path. The reason
 * is cut as a delivery cuts it; `status --json` keeps it whole (task 011-02).
 */
export function unknownFileText(f: UnknownTestFile): string {
  const name = testFileText(f.testFile);
  const what = f.ran ? "ran, nothing recorded" : "no result";
  const why = f.reason === null ? "no reason was kept" : cap(f.reason, SUMMARY_MAX_CHARS);
  const samples = f.samples.length === 0 ? "" : ` (paths: ${f.samples.join(", ")})`;
  return `${name}: ${what}: ${why}${samples}`;
}

/**
 * Row 011-443 (gh-142): whether `row`, a file with `count` results, none at
 * its key, was keyed after `refined`, the last revision the runner listed,
 * as a content pass keys a new test file: the listing still to come queues
 * it, so nothing has queued it yet and nothing needs to.
 */
export function keyedUnlisted(
  row: TestFileKeyRecord,
  refined: RevisionNumber | null | undefined,
  count: number,
): boolean {
  return (
    count === 0 &&
    row.key !== null &&
    row.pending === null &&
    refined !== null &&
    refined !== undefined &&
    row.revision > refined
  );
}
