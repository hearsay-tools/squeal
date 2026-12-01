import { isRecord } from "../fs/json.js";
import { testFileId } from "../keys/reverse-index.js";
import { storedNotRun } from "../not-run.js";
import type { EpochMs, RelativePath, RevisionNumber, WorktreeId } from "../types/common.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { NotRunReason } from "../types/not-run.js";
import type { UnknownCause } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";

/*
 * Task 001-403: why each test file is `unknown`, by the key it was marked at,
 * so status and an abandoned checkpoint name the file and its reason (spec
 * 001 D5, D12). The sink keeps a reason only on a file's known checks; a file
 * that never stored a result has none, and its reason was lost. One JSON row
 * per worktree; a file's entry stands while its key is the one it names.
 */

/** The most sample paths kept per file. */
export const UNKNOWN_SAMPLES_KEPT = 3;

/** The most files kept per worktree, newest first. */
export const UNKNOWN_FILES_KEPT = 256;

/** One file's entry. */
export interface UnknownFileRecord {
  readonly testFile: TestFileRef;
  /** The key it was marked `unknown` at; `null` for an unkeyed file. */
  readonly key: CheckKey | null;
  readonly reason: string;
  /** Its run completed but stored nothing (inputs that never held still), as against no run ending. */
  readonly ran: boolean;
  /** A few of the paths that moved its key, when that is the reason. */
  readonly samples: readonly RelativePath[];
  readonly revision: RevisionNumber;
  readonly at: EpochMs;
  /**
   * Row 011-27: why, where the reason's words alone do not say what advances
   * it; absent otherwise and in a record from a daemon before it, which
   * status treats as any other reason.
   */
  readonly cause?: RecordedCause;
  /**
   * Row 026-74: why the run or planning call did not happen, as a value.
   * Row 026-79: `null` in records written from now on when there is no
   * not-run reason; absent only in records written before row 026-79.
   */
  readonly notRun?: NotRunReason | null;
}

/** The causes the scheduler records with a file; status derives `never-run`. */
export type RecordedCause = Exclude<UnknownCause, "never-run">;

export function unknownFilesMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("unknownFiles", worktreeId);
}

/** The worktree's entries by `testFileId`; empty when none or unreadable. */
export function readUnknownFiles(
  store: Store,
  worktreeId: WorktreeId,
): Map<string, UnknownFileRecord> {
  const entries = [...readStoredUnknownFiles(store, worktreeId).values()].map(knownFields);
  return new Map(entries.map((e) => [testFileId(e.testFile), e]));
}

/**
 * Writes `marked` over the stored entries, inside the caller's transaction.
 * An entry `stands` decides is kept; the newest `UNKNOWN_FILES_KEPT` stay.
 */
export function recordUnknownFiles(
  store: Store,
  worktreeId: WorktreeId,
  marked: readonly UnknownFileRecord[],
  stands: (entry: UnknownFileRecord) => boolean,
): void {
  // Read raw stored entries so an earlier entry's explicit `notRun: null` (or legacy absence) stays intact.
  const entries = readStoredUnknownFiles(store, worktreeId);
  for (const entry of marked) {
    const id = testFileId(entry.testFile);
    entries.delete(id);
    entries.set(id, entry);
  }
  const kept = [...entries.values()].filter(stands).slice(-UNKNOWN_FILES_KEPT);
  store.meta.set(unknownFilesMetaKey(worktreeId), JSON.stringify(kept));
}

function readStoredUnknownFiles(
  store: Store,
  worktreeId: WorktreeId,
): Map<string, UnknownFileRecord> {
  const raw = store.meta.get(unknownFilesMetaKey(worktreeId));
  if (raw === null) return new Map();
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return new Map();
  }
  if (!Array.isArray(value)) return new Map();
  return new Map(value.filter(isEntry).map((e) => [testFileId(e.testFile), e]));
}

/** At most `UNKNOWN_SAMPLES_KEPT` of `paths`, sorted. */
export function samplesOf(paths: Iterable<RelativePath>): RelativePath[] {
  return [...new Set(paths)].sort().slice(0, UNKNOWN_SAMPLES_KEPT);
}

const CAUSES: readonly RecordedCause[] = ["timeout", "install", "runner", "setup"];

function isEntry(value: unknown): value is UnknownFileRecord {
  if (!isRecord(value) || !isRecord(value.testFile)) return false;
  return (
    typeof value.testFile.path === "string" &&
    typeof value.testFile.project === "string" &&
    (value.key === null || typeof value.key === "string") &&
    typeof value.reason === "string" &&
    typeof value.ran === "boolean" &&
    Array.isArray(value.samples) &&
    value.samples.every((p) => typeof p === "string") &&
    typeof value.revision === "number" &&
    typeof value.at === "number"
  );
}

/** `entry` without a `cause` this reader does not know, a newer daemon's, and with the not-run reason its reader may use. */
function knownFields(entry: UnknownFileRecord): UnknownFileRecord {
  let next = entry;
  if (next.cause !== undefined && !CAUSES.includes(next.cause)) {
    const { cause: _cause, ...rest } = next;
    next = rest;
  }
  // The value as stored, else what a record of a release before 0.1.684 says (`storedNotRun`).
  const { notRun: stored, ...rest } = next;
  const notRun = storedNotRun(stored, next.reason);
  return notRun === undefined ? rest : { ...rest, notRun };
}
