import { isRecord } from "../fs/json.js";
import { pruneRekeyed } from "../scheduler/rekeyed-record.js";
import type { EpochMs, RevisionNumber, WorktreeId } from "../types/common.js";
import type {
  CaughtUp,
  Consumer,
  Delta,
  DeltaEntry,
  EditsLate,
  OwnEdits,
} from "../types/delivery.js";
import type { KnownState } from "../types/state.js";
import type { StatusHeader } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import {
  endLate,
  forgetLate,
  type LateNotes,
  lateIsOpen,
  lateNotes,
  type OwnRead,
} from "./late.js";
import { type Own, ownCount, readOwn } from "./own-count.js";
import { parkedEditsSinces } from "./registered.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow } from "./session-rows/row.js";
import { readAll } from "./slots.js";

/*
 * Tasks 001-223 and 001-224 (spec 005 D6, proposals a and c): what a
 * delivery says about the consumer's own edits. The files they re-keyed are
 * those the scheduler's attribution names (task 001-186), which the daemon
 * keeps in the store for hooks (`readRekeyed`, review wave 13u B1, task
 * 001-238): a file whose latest re-key came after the consumer's edit state
 * began, owed while its earliest unresolved re-key has no result. A key a
 * backlog merely runs again, or a first listing, is never recorded. Row
 * 005-93 (c): a change delivery's news header counts those files and the
 * ones owed; once none is owed, the count starts again from that revision,
 * unless a late state is open (row 005-97: until caught up or a failure ends
 * it). A confirmation run at the same key after the edit's result (001-171)
 * owes nothing; `status --wait` holds for no such run (task 001-196).
 *
 * Each consumer keeps the revision its edits are counted from and whether
 * the 001-224 line was said, in one slot. When it leaves, both are parked
 * with its registration (`park`) and restored if the same session comes back
 * (review wave 13u B2; row 005-100 for the revision, so a resumed session's
 * count goes on). A registration of a consumer still registered keeps both.
 */

/** `meta` key of the consumers' edit state: the revision their edits count from, and whether 001-224 was said. */
export function editsMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("edits", worktreeId);
}

interface EditState {
  /** Edits after this revision are the ones the own count counts. */
  readonly since: RevisionNumber;
  /** Whether the 001-224 line was said. */
  readonly said: boolean;
}

export const editsRow = defineRow({
  name: "edits",
  key: editsMetaKey,
  parse: (stored): EditState | null => {
    if (!isRecord(stored) || typeof stored.since !== "number") return null;
    return { since: stored.since, said: stored.said === true };
  },
  stored: (value) => value,
  clear: "write",
  end: {
    clears: true,
    parks: (value) => ({ said: value?.said === true, editsSince: value?.since ?? null }),
    after: prune,
  },
  registration: {
    at: "resumed",
    next: ({ header, resumed }) => ({
      since: resumed?.editsSince ?? header.revision,
      said: resumed?.said === true,
    }),
  },
  tell: { as: "hand", step: "notes" },
});

function readState(store: Store, consumer: Consumer): EditState | null {
  return readRow(store, consumer, editsRow);
}

function writeState(store: Store, consumer: Consumer, state: EditState | null): void {
  writeRow(store, consumer, editsRow, state === null ? CLEAR : state);
}

/**
 * Counts `consumer`'s edits from after `revision`; `said` when a parked
 * registration of the same session had the 001-224 line said. Row 005-100:
 * a resumed session passes the revision its parked count counted from, a
 * first registration and a new session their registration's. Call inside
 * the registration's transaction, for a consumer not registered before; a
 * registered one keeps its state.
 */
export function startEdits(
  store: Store,
  consumer: Consumer,
  revision: RevisionNumber,
  said: boolean,
): void {
  writeState(store, consumer, { since: revision, said });
}

/**
 * What `park` keeps of `consumer`'s edit state: whether it was said the 001-224 line, and
 * (row 005-100) the revision its own count counts from, so a resumed session's goes on.
 */
export function editsToPark(
  store: Store,
  consumer: Consumer,
): { readonly said: boolean; readonly editsSince: RevisionNumber | null } {
  const state = readState(store, consumer);
  return { said: state?.said === true, editsSince: state?.since ?? null };
}

/** Drops `consumer`'s edit state. Call inside the unregistration's transaction. */
export function forgetEdits(store: Store, consumer: Consumer): void {
  writeState(store, consumer, null);
  forgetLate(store, consumer);
  prune(store, consumer.worktreeId);
}

/**
 * Drops the record's resolved entries no registered consumer's edits can count, nor a parked
 * one's that may resume (row 005-100).
 */
function prune(store: Store, worktreeId: WorktreeId): void {
  const sinces = Object.values(readAll(store, editsMetaKey(worktreeId))).flatMap((v) =>
    isRecord(v) && typeof v.since === "number" ? [v.since] : [],
  );
  sinces.push(...parkedEditsSinces(store, worktreeId));
  pruneRekeyed(
    store,
    worktreeId,
    sinces.length === 0 ? Number.POSITIVE_INFINITY : Math.min(...sinces),
  );
}

/** What a delivery says about the consumer's edits, and what saying it records. */
export interface EditNotes {
  readonly sawEdit?: { readonly queued: number };
  /** Row 005-93 (c): the own count the news header shows; absent with no file affected. */
  readonly own?: OwnEdits;
  /** Row 005-97: the late and caught-up notices, at a tool boundary only. */
  readonly late?: EditsLate;
  readonly caughtUp?: CaughtUp;
  /** The test files (`testFileId`) the edits affect, the ones `sawEdit` counts. */
  readonly rekeyed: ReadonlySet<string>;
  /**
   * Records what was said: 001-224 once; the late state; and once none is owed and no late state
   * is open, edits count from this revision, only when the delivery's header `shown` the own count
   * (review 0.1.534 B1: a Stop's full header and the owed full counts hide it, so they leave the
   * count for later news). `failed`: the delivery carries a new failure, which ends a late state.
   * Row 005-142: a delivery off a tool boundary whose shown count says every file ran, with the
   * change feed not late (`feedLate`), closes an open late state, so no caught up repeats it.
   */
  readonly tell: (told: EditsShown) => void;
}

/** What a delivery's header showed of the consumer's edits; see `EditNotes.tell`. */
export interface EditsShown {
  readonly shown: boolean;
  readonly failed: boolean;
  readonly feedLate: boolean;
}

/** A tool boundary that is not a Stop, where late and caught up are said: its time and lazy header. */
export interface Boundary {
  readonly at: EpochMs;
  readonly header: () => StatusHeader;
}

/** How a delivery reads the notes: `countOnly` is a peek's; `boundary` a tool boundary's. */
export interface NotesRead {
  readonly countOnly?: boolean;
  readonly boundary?: Boundary | null;
}

/**
 * The notes on `consumer`'s edits after its edit state's revision. `null` with nothing to say,
 * before any edit, or for a consumer registered before these notes (no edit state).
 * `delivering` says the delivery has other news; without it, and with 001-224 said, only the
 * edit state is read, except at a `boundary`, where late and caught up are said (row 005-97).
 * `countOnly` is a peek's (review 0.1.534 B2): its news header counts the consumer's own files as
 * any other, but it says no first-edit line and spends none.
 */
export function editNotes(
  store: Store,
  consumer: Consumer,
  states: readonly KnownState[],
  delivering: boolean,
  { countOnly = false, boundary = null }: NotesRead = {},
): EditNotes | null {
  const state = readState(store, consumer);
  if (state === null || unread(state, delivering, { countOnly, boundary })) return null;
  const own = readOwn(store, consumer, state.since, states);
  if (own === null) return null;
  const { lateness, lateOpen } = lateOf(store, consumer, own, boundary);
  // An edit that queued nothing (one made while awaiting an install) has no results to come.
  const counted = own.refined && own.files > 0;
  const sawEdit = state.said || countOnly || !counted ? undefined : { queued: own.files };
  const late = lateParts(lateness);
  const said = sawEdit !== undefined || Object.keys(late).length > 0;
  if (!said && !(delivering && counted)) return null;
  const read: NotesState = { state, own, counted, sawEdit, lateness, lateOpen };
  return {
    ...(sawEdit === undefined ? {} : { sawEdit }),
    ...(counted ? { own: ownCount(own) } : {}),
    ...late,
    rekeyed: own.rekeyed,
    tell: (told) => recordNotes(store, consumer, read, told),
  };
}

/**
 * Whether a delivery reads only the edit state: once 001-224 was said (or on a peek), only a
 * delivery with other news, or a tool boundary, which may say late or caught up, carries a note.
 */
function unread(state: EditState, delivering: boolean, { countOnly, boundary }: NotesRead) {
  return (state.said || countOnly === true) && !delivering && (boundary ?? null) === null;
}

/** What `editNotes` read, for `recordNotes`. */
interface NotesState {
  readonly state: EditState;
  readonly own: Own;
  readonly counted: boolean;
  readonly sawEdit: EditNotes["sawEdit"];
  readonly lateness: LateNotes | null;
  readonly lateOpen: boolean;
}

/** `EditNotes.tell`: the late state, then the edit state, written only when it changes. */
function recordNotes(
  store: Store,
  consumer: Consumer,
  { state, own, counted, sawEdit, lateness, lateOpen }: NotesState,
  { shown, failed, feedLate }: EditsShown,
): void {
  if (!failed) lateness?.tell();
  // Row 005-142: off a tool boundary (no `lateness`), a shown count with none owed already told
  // the agent what caught up would; the late state closes here, so no boundary repeats it.
  const done = counted && own.owed.length === 0 && shown;
  const shownAll = done && !failed && lateOpen && lateness === null && !feedLate;
  if (shownAll) forgetLate(store, consumer);
  // Row 005-97: a late state keeps the count from its edits until caught up or a failure.
  const ended = !lateOpen || lateness?.caughtUp !== undefined || shownAll || failed;
  const move = done && ended;
  // Written only when it changes: once per said line, never per quiet delivery.
  if (!move && sawEdit === undefined) return;
  writeState(store, consumer, {
    since: move ? own.revision : state.since,
    said: state.said || sawEdit !== undefined,
  });
  if (move) prune(store, consumer.worktreeId);
}

/** What a delivery tells of the consumer's edits beside its entries (row 005-97). */
export interface EditTold {
  /** The delivery carries a new failure: it ends a late state, and no late or caught up rides on it. */
  readonly failed: boolean;
  /** The notes deliver by themselves: the 001-224 line where `alone` allows it, late, caught up. */
  readonly speaks: boolean;
  /** The delta's edit parts, with the 001-224 line as the delivery keeps it (`carriesEditResult`). */
  readonly parts: (
    sawEdit: EditNotes["sawEdit"],
  ) => Pick<Delta, "sawEdit" | "ownEdits" | "editsLate" | "caughtUp">;
}

/** `notes` as a delivery of `entries` tells them; `alone`: the 001-224 line may deliver by itself. */
export function editTold(
  notes: EditNotes | null,
  entries: readonly DeltaEntry[],
  alone: boolean,
): EditTold {
  const failed = entries.some((e) => e.kind !== "fail-retired" && e.to === "fail");
  const late = failed ? undefined : notes?.late;
  const caughtUp = failed ? undefined : notes?.caughtUp;
  return {
    failed,
    speaks: (alone && notes?.sawEdit !== undefined) || late !== undefined || caughtUp !== undefined,
    parts: (sawEdit) => ({
      ...(sawEdit === undefined ? {} : { sawEdit }),
      ...(notes?.own === undefined ? {} : { ownEdits: notes.own }),
      ...(late === undefined ? {} : { editsLate: late }),
      ...(caughtUp === undefined ? {} : { caughtUp }),
    }),
  };
}

/**
 * Records what a delivery told of `notes`: `shown`, its header showed the own count (`showsOwnCount`);
 * `failed`, it carries a new failure; `feedLate`, its header's change feed is late (row 005-142).
 * Review 0.1.530 B1: a delivered new failure ends the late state on every path, with or without
 * notes. Call inside the delivery's transaction.
 */
export function tellEdits(
  store: Store,
  consumer: Consumer,
  notes: EditNotes | null,
  told: EditsShown,
): void {
  notes?.tell(told);
  if (told.failed) endLate(store, consumer);
}

/**
 * The late notes at a `boundary`, and whether a late state is open. Review 0.1.530 B1: the late
 * state is read on every path, so a delivery that may not say caught up (Stop, the waiter, the
 * turn start, a peek) keeps the count that caught up counts.
 */
function lateOf(
  store: Store,
  consumer: Consumer,
  own: OwnRead,
  boundary: Boundary | null,
): { readonly lateness: LateNotes | null; readonly lateOpen: boolean } {
  if (boundary === null) return { lateness: null, lateOpen: lateIsOpen(store, consumer) };
  const lateness = lateNotes(store, consumer, own, boundary.at, boundary.header);
  return { lateness, lateOpen: lateness?.open ?? false };
}

/** The late and caught-up parts of `EditNotes`, as `lateNotes` gave them. */
function lateParts(lateness: LateNotes | null): Pick<EditNotes, "late" | "caughtUp"> {
  if (lateness === null) return {};
  return {
    ...(lateness.late === undefined ? {} : { late: lateness.late }),
    ...(lateness.caughtUp === undefined ? {} : { caughtUp: lateness.caughtUp }),
  };
}
