import { heldUntilAsked } from "../daemon/check-groups.js";
import { readPolicy } from "../daemon/policy.js";
import { testFileId } from "../keys/reverse-index.js";
import { readCheckpointProgress } from "../scheduler/checkpoint-progress.js";
import { isRefined } from "../scheduler/refined.js";
import { type RekeyedEntry, readRekeyed } from "../scheduler/rekeyed-record.js";
import { groupView } from "../scheduler/slow.js";
import { testFileKeyOf } from "../state/derive.js";
import { groupTextsShown, onRequestFiles, testsAtEdit } from "../state/groups.js";
import { laneReads } from "../state/lane-reads.js";
import type { CheckId } from "../types/check.js";
import type { RevisionNumber, WorktreeId } from "../types/common.js";
import type { Consumer, OwnEdits } from "../types/delivery.js";
import type { KnownState } from "../types/state.js";
import type { StatusHeader } from "../types/status.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type { EditNotes } from "./edits.js";
import type { OwedFile, OwnRead } from "./late.js";
import { registration } from "./registered.js";

/*
 * Row 005-93 (c): the consumer's own edits that `editNotes` (`edits.ts`) counts: the files they
 * re-keyed, those owed, and those with an unknown check (row 005-120 moved them here).
 */

/**
 * The own count of `own`, its unknown files only when there are any, and its start (`since`) only
 * when it spans edits before the latest revision (row 005-162).
 */
export function ownCount(own: Own): OwnEdits {
  const count = { files: own.files, owed: own.owed.length };
  const counted = own.unknown === 0 ? count : { ...count, unknown: own.unknown };
  return own.spans ? { ...counted, since: own.since } : counted;
}

/** `OwnRead` with the ids of the files the edits affect. */
export interface Own extends OwnRead {
  /** The ids (`testFileId`) of the files the edits affect. */
  readonly rekeyed: ReadonlySet<string>;
  /** Row 005-162: whether a counted file was last re-keyed before the latest revision. */
  readonly spans: boolean;
}

/**
 * The consumer's edits after `since` at the latest revision; `null` with none. Until the latest
 * revision's runner part is applied (`isRefined`), the files it adds have no key, so none is
 * counted (`refined: false`, which only the late state reads). A file is owed while its re-key
 * has no result at its key (row 005-93); its edit is that re-key, or the first revision after
 * `since` for one made before it. `states` need hold only the states not `pass`: only an
 * `unknown` one counts (`unknownFiles`), so a marked consumer's narrow read (spec 024 D2,
 * `relevantStates`) counts as the full list does.
 */
export function readOwn(
  store: Store,
  consumer: Consumer,
  since: RevisionNumber,
  states: readonly KnownState[],
): Own | null {
  const { worktreeId } = consumer;
  const revision = store.revisions.latest(worktreeId)?.number ?? 0;
  if (revision <= since) return null;
  const gaps = registration(store, consumer)?.gaps ?? [];
  const first = firstEdit(store, worktreeId, since, gaps, revision);
  if (first === null) return null;
  const none = {
    since,
    revision,
    files: 0,
    owed: [],
    unknown: 0,
    rekeyed: new Set<string>(),
    spans: false,
  };
  if (!isRefined(store, worktreeId, revision)) return { ...none, refined: false };
  const keyRows = store.testFileKeys.list(worktreeId);
  const rows = new Map(keyRows.map((k) => [testFileId(k.testFile), k]));
  const entries = [...readRekeyed(store, worktreeId)].flatMap(([id, entry]) => {
    const row = rows.get(id);
    // An unkeyed file has no result to come; a re-key before the first edit is not the edit's.
    return row === undefined || row.key === null || entry.last < first ? [] : [{ id, row, entry }];
  });
  const held = heldFiles(store, worktreeId, keyRows, entries);
  const rekeyed: TestFileKeyRecord[] = [];
  const owed: OwedFile[] = [];
  let spans = false;
  for (const { id, row, entry } of entries) {
    if (held.has(id)) continue;
    rekeyed.push(row);
    spans ||= entry.last < revision;
    // Owed while its re-key has no result at its key (row 005-93): a confirmation run at the same
    // key after the edit's result (001-171) owes nothing.
    if (entry.open !== null) owed.push({ file: row.testFile, from: Math.max(entry.open, first) });
  }
  return {
    since,
    revision,
    refined: true,
    files: rekeyed.length,
    owed,
    unknown: unknownFiles(rekeyed, states),
    rekeyed: new Set(rekeyed.map((k) => testFileId(k.testFile))),
    spans,
  };
}

/** A revision range `(after, upTo]` that is not the consumer's (`Registration.gaps`). */
type Gaps = readonly (readonly [RevisionNumber, RevisionNumber])[];

/**
 * Row 005-143: the earliest revision after `since`, outside `gaps` and not a start scan, that
 * changed a path not git-ignored; `null` with none. A revision of ignored paths alone (a
 * `.venv` written before the first edit) is no edit of the consumer's. One range read, as
 * `changedAfter` reads it.
 */
function firstEdit(
  store: Store,
  worktreeId: WorktreeId,
  since: RevisionNumber,
  gaps: Gaps,
  revision: RevisionNumber,
): RevisionNumber | null {
  for (const { number, trigger, changes } of store.revisions.range(
    worktreeId,
    Math.max(since - 1, 0),
    revision,
  )) {
    if (number <= since || trigger === "start") continue;
    if (gaps.some(([after, upTo]) => number > after && number <= upTo)) continue;
    if (changes.some((change) => change.ignored !== true)) return number;
  }
  return null;
}

/** One re-keyed file the own count reads: its id, its key row and its re-key entry. */
interface Counted {
  readonly id: string;
  readonly row: TestFileKeyRecord;
  readonly entry: RekeyedEntry;
}

const NONE_HELD: ReadonlySet<string> = new Set();

/**
 * Row 005-143: of `entries`, the unrun files (`testFileId`) held for a later moment while the
 * repository runs tests at `edit` (`testsAtEdit`): a `commit` or `manual` file on request
 * (`onRequestFiles`) or not queued, and a `stop` file not running that no `run --all`, whole-group
 * request or narrow ask at its key runs now. Their results do not come with the edit's, so they
 * are neither late nor counted. With no test group at `edit` (019-49) or no `checks` key, none;
 * nothing beyond the worktree row is read unless a file is owed.
 */
function heldFiles(
  store: Store,
  worktreeId: WorktreeId,
  keyRows: readonly TestFileKeyRecord[],
  entries: readonly Counted[],
): ReadonlySet<string> {
  if (!entries.some(({ entry }) => entry.open !== null)) return NONE_HELD;
  const root = store.worktrees.get(worktreeId)?.root;
  const policy = root === undefined ? null : readPolicy(root);
  if (policy === null || !groupTextsShown(policy) || !testsAtEdit(policy, keyRows))
    return NONE_HELD;
  const view = groupView(policy);
  const reads = laneReads(store, worktreeId);
  const onRequest = onRequestFiles(store, worktreeId, keyRows, policy, reads);
  let stopFree: boolean | undefined;
  const stopRuns = (group: string, id: string, key: string | null) => {
    stopFree ??= runAllOpen(store, worktreeId);
    const { requested, narrow } = reads.requests();
    return stopFree || requested.has(group) || (key !== null && narrow.get(id) === key);
  };
  const held = new Set<string>();
  for (const { id, row, entry } of entries) {
    if (entry.open === null) continue;
    const group = view.of(row.testFile);
    if (group.index === null) continue;
    const asked = heldUntilAsked(group.at) && (onRequest.has(id) || row.pending === null);
    const stop =
      group.at === "stop" && row.pending !== "running" && !stopRuns(group.name, id, row.key);
    if (asked || stop) held.add(id);
  }
  return held;
}

/** Whether a `run --all` checkpoint is open or owed, as `onRequestFiles` reads it. */
function runAllOpen(store: Store, worktreeId: WorktreeId): boolean {
  const progress = readCheckpointProgress(store, worktreeId);
  if (progress?.kind !== "run-all") return false;
  return progress.owed !== undefined || store.checkpoints.get(progress.id)?.end === null;
}

/**
 * Task 001-396: whether the 001-224 line would sit in the message that is
 * the edit's result. It would say "queued N; results arrive with later tool
 * calls" beside the result of a file it counts and a header with nothing
 * pending: a file the edit affects can still be pending on its row, a
 * new failure's confirmation run at the same key (001-171), which holds no
 * check. The line is then left out, and spent.
 */
export function carriesEditResult(
  notes: EditNotes,
  checks: readonly CheckId[],
  header: StatusHeader,
): boolean {
  if (notes.sawEdit === undefined) return false;
  const pending =
    header.counts.pending > 0 ||
    header.testFilesWithoutChecks.pending > 0 ||
    header.runnerPartPending === true;
  return !pending && checks.some((check) => notes.rekeyed.has(testFileKeyOf(check)));
}

/** Of `rekeyed`, the files with an unknown check: no result. */
function unknownFiles(
  rekeyed: readonly TestFileKeyRecord[],
  states: readonly KnownState[],
): number {
  const unknown = new Set(
    states.filter((s) => s.outcome === "unknown").map((s) => testFileKeyOf(s.check)),
  );
  return rekeyed.filter((k) => unknown.has(testFileId(k.testFile))).length;
}
