import { storedNotRun } from "../not-run.js";
import { readDaemonNotes } from "../notes.js";
import {
  baseFacts,
  IDLE_RELEASED_PREFIX,
  type RemoteFacts,
  storedFacts,
} from "../runner-host/remote/summary.js";
import type { WorktreeId } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import type { DaemonNote, LaneDown } from "../types/scheduler.js";
import type { DaemonLiveness, StatusHeader, StatusSnapshot } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";

/*
 * Row 026-20 (lessons D1, D2; spec 026 D12.1, vision principle 2). Two
 * facts of plain `squeal status` that only the daemon's notes held:
 *
 * - `remote`: the remote's one summary line (`summary.ts`), printed as
 *   `Remote: <line>`, present while the daemon's last summary is not empty.
 *   Review 0.1.623 B2: the daemon keeps it in a `meta` row of its own
 *   (`remoteSummary`), not among the notes, whose bounded list would drop
 *   it after `MAX_PERSISTED_NOTES` other notes. An empty summary removes
 *   the row; the worktree's removal removes it too.
 * - `listingFailed`: why the live daemon could not list the test files of
 *   the current revision, such as a remote refused under `whenLost:
 *   "not-run"`, while no test file is listed. Status then says so instead of
 *   "still starting" or "listed no test files". The next revision lists again.
 */

/** The text of the scheduler's note when a runner's `testFiles` threw (`tryRunner`). */
const LISTING_FAILED = "runner testFiles failed: ";

/** The `meta` key of `worktreeId`'s remote summary line (review 0.1.623 B2). */
function remoteSummaryMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("remoteSummary", worktreeId);
}

/** The `meta` key of `worktreeId`'s stored remote summary facts (row 026-81). */
function remoteFactsMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("remoteFacts", worktreeId);
}

/** The daemon's remote summary line of `worktreeId`; `undefined` when it has none. */
export function readRemoteSummary(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): string | undefined {
  const text = store.meta.get(remoteSummaryMetaKey(worktreeId));
  return text === null || text === "" ? undefined : text;
}

/**
 * Row 026-81: the daemon's remote summary facts of `worktreeId`, read from its
 * facts row when its `line` matches the summary row, else parsed from the
 * summary line (`storedFacts`); `undefined` when there is no summary line.
 */
export function readRemoteFacts(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): RemoteFacts | undefined {
  const line = readRemoteSummary(store, worktreeId);
  if (line === undefined) return undefined;
  const raw = store.meta.get(remoteFactsMetaKey(worktreeId));
  return storedFacts(parseJson(raw), line);
}

function parseJson(raw: string | null): unknown {
  if (raw === null) return undefined;
  try {
    return JSON.parse(raw);
  } catch {
    return undefined;
  }
}

/**
 * Keeps `text` as `worktreeId`'s remote summary line, with `facts` beside it
 * when given; an empty `text` removes both, and a write without `facts`
 * deletes any older facts row so it cannot outlive its line.
 */
export function writeRemoteSummary(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
  text: string,
  facts?: RemoteFacts,
): void {
  const key = remoteSummaryMetaKey(worktreeId);
  const factsKey = remoteFactsMetaKey(worktreeId);
  if (text === "") {
    store.meta.delete(key);
    store.meta.delete(factsKey);
    return;
  }
  store.meta.set(key, text);
  if (facts === undefined) store.meta.delete(factsKey);
  else store.meta.set(factsKey, JSON.stringify(facts));
}

/** Spec 026 D23.1 (row 026-52): the pool `worktreeId`'s daemon is bound to; `undefined`: none. */
export function readRemotePool(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): string | undefined {
  const pool = store.meta.get(worktreeMetaKey("remotePool", worktreeId));
  return pool === null || pool === "" ? undefined : pool;
}

/**
 * D23.1: keeps `pool` as the pool `worktreeId`'s daemon is bound to, as
 * the daemon knows it at the bind; an empty `pool` removes the row.
 */
export function writeRemotePool(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
  pool: string,
): void {
  const key = worktreeMetaKey("remotePool", worktreeId);
  if (pool === "") store.meta.delete(key);
  else store.meta.set(key, pool);
}

/**
 * The snapshot's `remote` field: the daemon's summary line, when it has
 * one; D14.6: its state; D23.1: the pool it is bound to, read from the
 * facts value when present, else from `remotePool` only beside a summary.
 */
export function remoteOf(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
  facts?: RemoteFacts | null,
): { remote?: string; remoteState?: "dormant"; remotePool?: string } {
  const resolved = facts === undefined ? readRemoteFacts(store, worktreeId) : facts;
  if (resolved === undefined || resolved === null) return {};
  const pool = resolved.pool ?? readRemotePool(store, worktreeId);
  return {
    remote: resolved.line,
    ...(resolved.dormant ? { remoteState: "dormant" as const } : {}),
    ...(pool === undefined ? {} : { remotePool: pool }),
  };
}

/** Row 026-82: `remoteOf`'s fields and the `RemoteFacts` it read, from one store lookup. */
export function remoteSnapshot(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): {
  readonly fields: { remote?: string; remoteState?: "dormant"; remotePool?: string };
  readonly facts: RemoteFacts | undefined;
} {
  const facts = readRemoteFacts(store, worktreeId);
  return { fields: remoteOf(store, worktreeId, facts ?? null), facts };
}

/** Stored facts (preferred), or a bare summary line (resolved through `storedFacts`). */
export type RemoteSummaryInput = RemoteFacts | string | undefined;

function factsOf(input: RemoteSummaryInput): RemoteFacts | undefined {
  return typeof input === "string" ? storedFacts(undefined, input) : input;
}

/**
 * Spec 026 D14.6: whether the remote is dormant, from its stored facts
 * (`dormantLine`, `stackFacts`); D29.3 (row 026-70): also under `"remote-key"`.
 */
export function remoteDormant(facts: RemoteSummaryInput): boolean {
  return factsOf(facts)?.dormant === true;
}

/** D14.6: a dormant remote and what starts it, as the unlisted and listed clauses say it. */
export const DORMANT_REASON = "dormant (starts on first code edit or squeal run)";

/** D14.6: the unlisted line of a dormant worktree with no listing of its own. */
export const DORMANT_UNLISTED = `tests not listed: remote ${DORMANT_REASON}`;

/**
 * Spec 026 D29.3 (row 026-70): why a keyed file of a dormant worktree with
 * no result is not run, from its facts: the remote is dormant and a code
 * edit or `squeal run` starts it; or, for a stack bound to no pool, what
 * `unboundNotRun` says. `null` while the remote is not dormant.
 */
export function dormantNotRun(facts: RemoteSummaryInput): string | null {
  const resolved = factsOf(facts);
  if (resolved?.dormant !== true) return null;
  const unbound = unboundNotRun(resolved);
  return unbound === null
    ? "not run: the remote is dormant; a code edit or `squeal run` starts it"
    : `not run: ${unbound}`;
}

/**
 * D21.4, D29.2 (row 026-70): why work of a stack bound to no pool is not
 * started, from its facts: under `whenFull: "wait"` the lease it waits
 * for and that it runs once a lease is claimed; under `"not-run"` the
 * pools' state and that it is not run until the next code edit or `squeal
 * run` (D23.1). `null` for any other standing.
 */
export function unboundNotRun(facts: RemoteSummaryInput): string | null {
  const resolved = factsOf(facts);
  if (resolved === undefined) return null;
  if (resolved.leaseWait !== null) {
    return `the remote is dormant, waiting for a lease (${resolved.leaseWait}); it runs once a lease is claimed`;
  }
  return resolved.noPoolFree === null
    ? null
    : `no pool is free (${resolved.noPoolFree}); it is not run until the next code edit or squeal run`;
}

/**
 * Spec 026 D21.3, D21.4 (row 026-54): the pools a stack waits on for a
 * lease, as its facts name them (`local 2/2, lan-1 unreachable`);
 * `null`: no lease wait.
 */
export function leaseWaitOf(facts: RemoteSummaryInput): string | null {
  return factsOf(facts)?.leaseWait ?? null;
}

/**
 * D14.6; D21.4: the unlisted line of a dormant worktree, from its facts:
 * a stack waiting for a lease says so and that the work runs once one is
 * free, not that it starts on the first code edit.
 */
export function dormantUnlisted(facts: RemoteSummaryInput): string {
  const pools = leaseWaitOf(facts);
  return pools === null ? DORMANT_UNLISTED : leaseWaitUnlisted(pools);
}

/** D21.4: the unlisted line of a stack waiting for a lease on `pools` (`leaseWaitOf`). */
export function leaseWaitUnlisted(pools: string): string {
  return `tests not listed: remote dormant, waiting for a lease (${pools}); they run once one is free`;
}

/**
 * Row 026-74 (decision 9): a worktree's daemon notes as `readDaemonNotes`
 * lists them, each with the not-run reason stored on it (a failed listing's;
 * `storedNotRun`). A second reader
 * and not a change of the first: the key-relevant bundle
 * (`test/keys/validity/entries/global.ts`) reads notes through
 * `readDaemonNotes`, and a change there moves the key-format baseline.
 */
export function readStatusDaemonNotes(store: Store, worktreeId: WorktreeId): readonly DaemonNote[] {
  // One read of the row (review 0.1.684: a second read took status over its SQL budget).
  const raw = store.meta.get(worktreeMetaKey("notes", worktreeId));
  const notes = readDaemonNotes({ meta: { get: () => raw } }, worktreeId);
  const extras = storedNoteExtras(raw);
  if (extras.size === 0) return notes;
  return notes.map((note) => {
    const extra = extras.get(noteId(note.at, note.topic, note.text));
    return extra === undefined ? note : { ...note, ...extra };
  });
}

type StoredNoteExtra = {
  readonly notRun?: NotRunReason;
  readonly laneDown?: LaneDown;
};

/** The stored `notRun` and `laneDown` values of each note that has one, by time, topic and text. */
function storedNoteExtras(raw: unknown): Map<string, StoredNoteExtra> {
  const extras = new Map<string, StoredNoteExtra>();
  if (typeof raw !== "string") return extras;
  let list: unknown;
  try {
    list = JSON.parse(raw);
  } catch {
    return extras;
  }
  if (!Array.isArray(list)) return extras;
  for (const item of list) {
    if (typeof item !== "object" || item === null) continue;
    const { at, topic, text, notRun, laneDown } = item as Record<string, unknown>;
    // A failed listing's note of a release before 0.1.684 holds its reason as a sentence.
    const listing = typeof text === "string" && text.startsWith(LISTING_FAILED);
    const reason = storedNotRun(notRun, listing ? text.slice(LISTING_FAILED.length) : "");
    const down = laneDownOf(laneDown);
    if (reason !== undefined || down !== undefined) {
      extras.set(noteId(at, topic, text), {
        ...(reason === undefined ? {} : { notRun: reason }),
        ...(down === undefined ? {} : { laneDown: down }),
      });
    }
  }
  return extras;
}

/** Row 026-82: validates a stored `laneDown` object; malformed values are ignored. */
function laneDownOf(value: unknown): LaneDown | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const { remote, state, why, since, whenLost } = value as Record<string, unknown>;
  if (typeof remote !== "string" || typeof why !== "string") return undefined;
  if (state !== "unreachable" && state !== "refused") return undefined;
  if (since !== null && typeof since !== "string") return undefined;
  if (whenLost !== "local" && whenLost !== "not-run") return undefined;
  return { remote, state, why, since, whenLost };
}

function noteId(at: unknown, topic: unknown, text: unknown): string {
  return JSON.stringify([at, typeof topic === "string" ? topic : null, text]);
}

/**
 * The snapshot's `listingFailed` field: the reason of the latest listing
 * failure at the current revision, while the live daemon has listed no test
 * file. A note of an earlier revision, or one a stopped daemon left, says nothing.
 */
export function listingFailedOf(
  notes: readonly DaemonNote[],
  header: Pick<StatusHeader, "revision" | "testFilesListed">,
  daemon: DaemonLiveness,
): { listingFailed?: string; listingFailedNotRun?: NotRunReason } {
  if (header.testFilesListed !== false || daemon.state !== "alive") return {};
  const note = notes.findLast((n) => n.text.startsWith(LISTING_FAILED));
  if (note === undefined || note.revision !== header.revision) return {};
  return {
    listingFailed: note.text.slice(LISTING_FAILED.length),
    ...(note.notRun == null ? {} : { listingFailedNotRun: note.notRun }),
  };
}

/**
 * Spec 026 D17.1 (row 026-46): the summary line once the idle sleep let
 * the worktree's shared machine go: `remote machine released after 5 min
 * idle; the next run claims one`.
 */
export function idleReleasedLine(minutes: number): string {
  return `${IDLE_RELEASED_PREFIX}${minutes} min idle; the next run claims one`;
}

/** Row 026-81: the idle-release summary line and facts (`idleReleasedLine`). */
export function idleReleasedFacts(minutes: number): RemoteFacts {
  return { ...baseFacts(idleReleasedLine(minutes)), idleReleased: true };
}

/**
 * `Remote: <line>` while a remote lane is named for the worktree (D12.1);
 * D17.1: the idle release's line as it is.
 */
export function remoteLines(s: Pick<StatusSnapshot, "remote">): string[] {
  if (s.remote === undefined) return [];
  return storedFacts(undefined, s.remote).idleReleased ? [s.remote] : [`Remote: ${s.remote}`];
}

/**
 * The unlisted line: why the listing failed, that the remote is dormant
 * (D14.6: it never borrows another worktree's list; D21.4: or waits for a
 * lease), or that Squeal is still starting (`fallback`).
 */
export function unlistedText(
  s: Pick<StatusSnapshot, "listingFailed" | "remoteState" | "remote">,
  fallback: string,
): string {
  if (s.listingFailed === undefined)
    return s.remoteState === "dormant" ? dormantUnlisted(s.remote) : fallback;
  return `The daemon could not list this worktree's test files: ${s.listingFailed}. It lists them again at the next revision.`;
}
