import { parseNotRunReason } from "../not-run.js";
import type { WorktreeId } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import { type DaemonNote, MAX_PERSISTED_NOTES, type StoppedProcesses } from "../types/scheduler.js";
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

/** The daemon's remote summary line of `worktreeId`; `undefined` when it has none. */
export function readRemoteSummary(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): string | undefined {
  const text = store.meta.get(remoteSummaryMetaKey(worktreeId));
  return text === null || text === "" ? undefined : text;
}

/** Keeps `text` as `worktreeId`'s remote summary line; an empty `text` removes it. */
export function writeRemoteSummary(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
  text: string,
): void {
  const key = remoteSummaryMetaKey(worktreeId);
  if (text === "") store.meta.delete(key);
  else store.meta.set(key, text);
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
 * one; D14.6: its state; D23.1: the pool it is bound to, read only beside
 * a summary.
 */
export function remoteOf(
  store: Pick<Store, "meta">,
  worktreeId: WorktreeId,
): { remote?: string; remoteState?: "dormant"; remotePool?: string } {
  const text = readRemoteSummary(store, worktreeId);
  if (text === undefined) return {};
  const pool = readRemotePool(store, worktreeId);
  return {
    remote: text,
    ...(remoteDormant(text) ? { remoteState: "dormant" as const } : {}),
    ...(pool === undefined ? {} : { remotePool: pool }),
  };
}

/**
 * Spec 026 D14.6: the summary line of a dormant remote, `<provider> dormant:
 * ...` (`daemon-lane.ts`, `DORMANT_TEXT`); D29.3 (row 026-70): under
 * `"remote-key"`, `<provider> (<machine>, dormant): ...` (`dormantLine`).
 */
export function remoteDormant(summary: string | undefined): boolean {
  return summary !== undefined && /^\S+ (?:dormant|\([^()]*, dormant\)): /.test(summary);
}

/** D14.6: a dormant remote and what starts it, as the unlisted and listed clauses say it. */
export const DORMANT_REASON = "dormant (starts on first code edit or squeal run)";

/** D14.6: the unlisted line of a dormant worktree with no listing of its own. */
export const DORMANT_UNLISTED = `tests not listed: remote ${DORMANT_REASON}`;

/**
 * Spec 026 D29.3 (row 026-70): why a keyed file of a dormant worktree with
 * no result is not run, from its summary: the remote is dormant and a code
 * edit or `squeal run` starts it; or, for a stack bound to no pool, what
 * `unboundNotRun` says. `null` while the summary is not dormant.
 */
export function dormantNotRun(summary: string | undefined): string | null {
  if (!remoteDormant(summary)) return null;
  const unbound = unboundNotRun(summary);
  return unbound === null
    ? "not run: the remote is dormant; a code edit or `squeal run` starts it"
    : `not run: ${unbound}`;
}

/**
 * D21.4, D29.2 (row 026-70): why work of a stack bound to no pool is not
 * started, from its summary: under `whenFull: "wait"` the lease it waits
 * for and that it runs once a lease is claimed; under `"not-run"` the
 * pools' state and that it is not run until the next code edit or `squeal
 * run` (D23.1). `null` for any other summary.
 */
export function unboundNotRun(summary: string | undefined): string | null {
  const pools = leaseWaitOf(summary);
  if (pools !== null) {
    return `the remote is dormant, waiting for a lease (${pools}); it runs once a lease is claimed`;
  }
  const full =
    summary === undefined
      ? null
      : /^\S+ dormant: no pool free \((.*)\); not run until the next code edit or squeal run/.exec(
          summary,
        );
  return full === null
    ? null
    : `no pool is free (${full[1] ?? ""}); it is not run until the next code edit or squeal run`;
}

/**
 * Spec 026 D21.3, D21.4 (row 026-54): the pools a stack waits on for a
 * lease, as its summary names them (`local 2/2, lan-1 unreachable`);
 * `null`: the summary names no lease wait.
 */
export function leaseWaitOf(summary: string | undefined): string | null {
  const match =
    summary === undefined ? null : /^\S+ dormant: waiting for lease: (.*)$/.exec(summary);
  return match === null ? null : (match[1] ?? "");
}

/**
 * D14.6; D21.4: the unlisted line of a dormant worktree, from its summary:
 * a stack waiting for a lease says so and that the work runs once one is
 * free, not that it starts on the first code edit.
 */
export function dormantUnlisted(summary: string | undefined): string {
  const pools = leaseWaitOf(summary);
  return pools === null ? DORMANT_UNLISTED : leaseWaitUnlisted(pools);
}

/** D21.4: the unlisted line of a stack waiting for a lease on `pools` (`leaseWaitOf`). */
export function leaseWaitUnlisted(pools: string): string {
  return `tests not listed: remote dormant, waiting for a lease (${pools}); they run once one is free`;
}

/**
 * Row 026-74 (decision 9): reads a worktree's persisted daemon notes with each
 * note's optional `notRun` reason (validated via `parseNotRunReason`, unknown
 * kinds dropped). Two readers exist because the key-relevant validity bundle
 * (`test/keys/validity/entries/global.ts`) reads notes through `readDaemonNotes`
 * in `src/core/notes.ts`, and a change there moves the key-format baseline.
 */
export function readStatusDaemonNotes(store: Store, worktreeId: WorktreeId): readonly DaemonNote[] {
  const raw = store.meta.get(worktreeMetaKey("notes", worktreeId));
  const notes = parseNoteList(raw).flatMap(toStatusNote).slice(-MAX_PERSISTED_NOTES);
  const latest = new Map<string, DaemonNote>();
  for (const note of notes) if (note.topic !== undefined) latest.set(note.topic, note);
  return notes.filter((note) => note.topic === undefined || latest.get(note.topic) === note);
}

function parseNoteList(raw: unknown): unknown[] {
  if (typeof raw !== "string") return [];
  try {
    const value: unknown = JSON.parse(raw);
    return Array.isArray(value) ? value : [];
  } catch {
    return [];
  }
}

function toStatusNote(item: unknown): DaemonNote[] {
  if (typeof item !== "object" || item === null) return [];
  const {
    at,
    revision,
    text,
    stopped: rawStopped,
    exitOf,
    topic,
    notRun: rawNotRun,
  } = item as Record<string, unknown>;
  if (typeof at !== "number" || typeof text !== "string") return [];
  if (revision !== null && typeof revision !== "number") return [];
  const stopped = stoppedOf(rawStopped);
  const notRun = parseNotRunReason(rawNotRun);
  return [
    {
      at,
      revision,
      text,
      ...(stopped === undefined ? {} : { stopped }),
      ...(typeof exitOf === "string" ? { exitOf } : {}),
      ...(typeof topic === "string" ? { topic } : {}),
      ...(notRun === undefined ? {} : { notRun }),
    },
  ];
}

function stoppedOf(value: unknown): StoppedProcesses | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const { what, commands } = value as Record<string, unknown>;
  if (typeof what !== "string" || !Array.isArray(commands)) return undefined;
  return commands.every((c) => typeof c === "string") ? { what, commands } : undefined;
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
    ...(note.notRun === undefined ? {} : { listingFailedNotRun: note.notRun }),
  };
}

/**
 * Spec 026 D17.1 (row 026-46): the summary line once the idle sleep let
 * the worktree's shared machine go: `remote machine released after 5 min
 * idle; the next run claims one`.
 */
export function idleReleasedLine(minutes: number): string {
  return `remote machine released after ${minutes} min idle; the next run claims one`;
}

/**
 * `Remote: <line>` while a remote lane is named for the worktree (D12.1);
 * D17.1: the idle release's line as it is.
 */
export function remoteLines(s: Pick<StatusSnapshot, "remote">): string[] {
  if (s.remote === undefined) return [];
  return s.remote.startsWith("remote machine released after ")
    ? [s.remote]
    : [`Remote: ${s.remote}`];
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
