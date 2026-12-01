import { testFileId } from "../keys/reverse-index.js";
import { testFileKeyOf } from "../state/derive.js";
import { type WorktreeStates, worktreeStatesOf } from "../state/file-class.js";
import { readHeaderOf } from "../state/header.js";
import { readWorktreeStates } from "../store/status-reads.js";
import type { CheckId } from "../types/check.js";
import type { WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { StatusHeader } from "../types/status.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type { FileRead, FullReading, Reading, WorktreeReads } from "../types/verdict.js";
import { listingMayChangeClosures } from "./listing-hold.js";

/*
 * Row 011-476 (`research/verdict.md`): each function is one moment of reading
 * the store, keeping the exact store call sequence and count pinned by
 * `test/verdict/read-moments.test.ts`.
 */

/**
 * The poll's read (task 011-42): reads only `files`' known states and key
 * rows (or every listed file's when `null`) and the header, never the whole
 * worktree's states for a few files.
 */
export function readSelected(
  store: Store,
  worktreeId: WorktreeId,
  files: readonly TestFileRef[] | null,
  fixed = false,
): Reading {
  const only = files ?? undefined;
  const states = worktreeStatesOf(store.knownStates.list(worktreeId, only));
  const keys = store.testFileKeys.list(worktreeId, only);
  const header = readHeaderOf(store, worktreeId, states, keys);
  return buildReading(store, worktreeId, states, keys, header, files, fixed);
}

/**
 * The run wait's and standalone verdict's read (spec 025 D11): counts the
 * worktree's states by SQL (`readWorktreeStates`), lists `files`' key rows,
 * reads the header, and computes failures for the counted files.
 */
export function readCounted(
  store: Store,
  worktreeId: WorktreeId,
  files: readonly TestFileRef[] | null = null,
  fixed = false,
): FullReading {
  const states = readWorktreeStates(store, worktreeId);
  const keys = store.testFileKeys.list(worktreeId, files ?? undefined);
  const header = readHeaderOf(store, worktreeId, states, keys);
  return readingOf(store, worktreeId, { states, keys, header }, files, fixed);
}

/**
 * The snapshot's read (rows 011-411, 011-421): reads no state, key row or
 * header from `store`, using `rows` already read. Calls `listingMayChangeClosures`
 * only when the listing is pending, the set is fixed and not whole.
 */
export function readingOf(
  store: Store,
  worktreeId: WorktreeId,
  rows: Pick<WorktreeReads, "states" | "keys" | "header">,
  files: readonly TestFileRef[] | null,
  fixed: boolean,
  leftOut?: ReadonlySet<string>,
): FullReading {
  const base = buildReading(
    store,
    worktreeId,
    rows.states,
    rows.keys,
    rows.header,
    files,
    fixed,
    leftOut,
  );
  const counted = base.files.filter((file) => file.leftOut !== true);
  const countedIds = new Set(counted.map((file) => file.id));
  const projects = new Set(counted.map((file) => file.row?.testFile.project));
  let tests = 0;
  let testFiles = 0;
  const failedSetupChecks: CheckId[] = [];
  // A failing state counts whatever its validity (pinned by case 5); a global setup never counts as a test file (decision 3).
  for (const state of rows.states.notable) {
    if (state.outcome !== "fail") continue;
    if (state.check.kind === "setup") {
      if (base.whole || projects.has(state.check.project)) failedSetupChecks.push(state.check);
      continue;
    }
    if (!countedIds.has(testFileKeyOf(state.check))) continue;
    if (state.check.kind === "test") tests++;
    else testFiles++;
  }
  return {
    ...base,
    failing: { tests, testFiles },
    failedSetups: failedSetupChecks.length,
    failedSetupChecks,
  };
}

function buildReading(
  store: Store,
  worktreeId: WorktreeId,
  states: WorktreeStates,
  keys: readonly TestFileKeyRecord[],
  header: StatusHeader,
  files: readonly TestFileRef[] | null,
  fixed: boolean,
  leftOut?: ReadonlySet<string>,
): Reading {
  const rowMap = new Map(keys.map((row) => [testFileId(row.testFile), row]));
  const whole = files === null;
  const fileReads: FileRead[] = [];
  if (whole) {
    for (const [id, row] of rowMap) {
      fileReads.push({
        id,
        testFile: row.testFile,
        row,
        checks: states.files.get(id)?.checks,
        ...(leftOut?.has(id) ? { leftOut: true } : {}),
      });
    }
  } else {
    const seen = new Set<string>();
    for (const testFile of files) {
      const id = testFileId(testFile);
      if (seen.has(id)) continue;
      seen.add(id);
      fileReads.push({
        id,
        testFile,
        row: rowMap.get(id),
        checks: states.files.get(id)?.checks,
        ...(leftOut?.has(id) ? { leftOut: true } : {}),
      });
    }
  }
  const listingPending = header.runnerPartPending === true;
  const awaitingInstall = header.awaitingInstall === true;
  const closuresMayChange =
    listingPending && fixed && !whole
      ? listingMayChangeClosures(
          store,
          worktreeId,
          header.revision,
          header.refinedRevision,
          fileReads.filter((file) => file.leftOut !== true).map((file) => file.row),
        )
      : undefined;
  return {
    revision: header.revision,
    listingPending,
    awaitingInstall,
    whole,
    fixed,
    ...(closuresMayChange === undefined ? {} : { closuresMayChange }),
    files: fileReads,
  };
}
