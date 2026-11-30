import { statSync } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";
import { lastScannedBy } from "../core/daemon/bootstrapped.js";
import { readInstallWait } from "../core/scheduler/install-wait.js";
import { covers, readRefined } from "../core/scheduler/refined.js";
import {
  DORMANT_UNLISTED,
  dormantUnlisted,
  leaseWaitOf,
  readRemoteSummary,
  remoteDormant,
} from "../core/status/remote-status.js";
import { capitalize } from "../core/text.js";
import type { AbsolutePath, EpochMs, RevisionNumber, WorktreeId } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import type { DaemonRecord, TestFileKeyRecord } from "../core/types/store-records.js";
import { type AddedPath, type DiscoveryProgress, progressOf } from "./named-discovery.js";
import type { NamedSelection, UnmatchedPath } from "./named-selection.js";
import { type RemoteOutage, storeOutage } from "./remote-outage-text.js";

/*
 * Row 023-26 (spec 023 lessons, round 3, Q7): while the daemon is starting,
 * or has not listed the test files of the latest revision, a named path that
 * selects nothing says nothing of its closure or of the listed files: the
 * listing it would be read against does not exist yet. The named wait goes
 * on until the listing or its deadline, and its text says only that Squeal
 * is still starting, the time so far and the next step.
 */

/** The listing a named selection's unmatched paths wait for (`NamedSelection.unlisted`). */
export interface SelectionUnlisted {
  /**
   * `null`: the daemon has not listed this worktree's test files yet, as
   * `StatusHeader.testFilesListed` reads it; else the revision whose test
   * files it has not listed yet (`runnerPartPending`).
   */
  readonly revision: RevisionNumber | null;
  /**
   * Review wave-16 B2: with the listing done, the named paths that changed on
   * disk after the newest listed revision (`newToListing`), which no listing
   * holds yet; `revision` is then that listed revision. Absent: the whole
   * listing is not done.
   */
  readonly paths?: readonly string[];
  /**
   * Set by a named wait that returned while a daemon held the worktree: the
   * time so far, since the daemon started (`revision` `null`) or since the
   * revision was recorded, in ms.
   */
  readonly forMs?: number;
  /**
   * Spec 026 D14.6 (row 026-44): the worktree is not listed because its
   * remote is dormant; it lists only once a code edit or a run wakes it.
   */
  readonly dormant?: true;
  /**
   * Spec 026 D21.4 (row 026-54): the dormant remote's unlisted line when it
   * is a stack waiting for a lease (`dormantUnlisted`); absent: the plain one.
   */
  readonly text?: string;
  /**
   * Row 026-59 (#330): a remote refused or lost under `whenLost: "not-run"`
   * holds the listing (`storeOutage`), so the selection is unknown, not
   * empty, until the remote is ready.
   */
  readonly outage?: RemoteOutage;
  /**
   * Row 011-443 (gh-142): what the listing has done so far, from this
   * worktree's key rows; absent for a path new to a done listing.
   */
  readonly progress?: DiscoveryProgress;
  /**
   * Row 011-443: of the named paths that select nothing, those a revision
   * not listed yet adds (a change with no old content); absent with none.
   */
  readonly adds?: readonly string[];
  /**
   * Review 0.1.677 S1: `adds`, each with the pending revision that adds it,
   * which with several revisions pending may be earlier than `revision`.
   */
  readonly addedAt?: readonly AddedPath[];
}

/**
 * The listing this worktree has not finished, from `rows`, its listed test
 * files: none listed and no full pass completed (or an install awaited), as
 * the header's `testFilesListed` reads it; else the latest revision when its
 * runner part is not applied. `null`: the listing is done.
 */
export function listingOf(
  store: Store,
  worktreeId: WorktreeId,
  rows: readonly TestFileKeyRecord[],
): SelectionUnlisted | null {
  if (rows.length === 0) {
    const awaiting = readInstallWait(store, worktreeId) !== null;
    if (awaiting || store.checkpoints.lastCompletedFull(worktreeId) === null) {
      // D14.6: a dormant remote is why, while its summary says so; D21.4: and a lease wait.
      const summary = readRemoteSummary(store, worktreeId);
      if (!remoteDormant(summary)) {
        return withOutage(store, worktreeId, { revision: null, progress: progressOf(rows) });
      }
      return leaseWaitOf(summary) === null
        ? { revision: null, dormant: true }
        : { revision: null, dormant: true, text: dormantUnlisted(summary) };
    }
  }
  const latest = store.revisions.latest(worktreeId)?.number ?? 0;
  if (covers(readRefined(store, worktreeId), latest)) return null;
  return withOutage(store, worktreeId, { revision: latest, progress: progressOf(rows) });
}

/** Row 026-59: `unlisted` with the remote outage that holds the listing, when one is recorded. */
function withOutage(
  store: Store,
  worktreeId: WorktreeId,
  unlisted: SelectionUnlisted,
): SelectionUnlisted {
  const outage = storeOutage(store, worktreeId, [], true);
  return outage === null ? unlisted : { ...unlisted, outage };
}

/**
 * Review wave-16 B2: of `rels`, paths that select nothing in a done listing,
 * those whose file changed (its ctime) after the newest listed revision was
 * recorded and after the daemon that listed it finished its start scan, as
 * `retry`'s new-file check reads it (row 011-134): a new test file the
 * watcher has not recorded yet. With neither time known, none.
 */
export function newToListing(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  rels: readonly string[],
): string[] {
  if (rels.length === 0) return [];
  const latest = store.revisions.latest(worktreeId);
  const times = [latest?.createdAt, lastScannedBy(store, worktreeId) ?? undefined].filter(
    (t): t is number => t !== undefined && Number.isFinite(t),
  );
  if (times.length === 0) return [];
  const listedAt = Math.max(...times);
  return rels.filter((rel) => {
    const stat = statSync(join(root, rel), { throwIfNoEntry: false });
    return stat?.isFile() === true && stat.ctimeMs > listedAt;
  });
}

/** Review wave-16 B2: the unmatched files new to a done listing, as `unlisted`; `null` with none. */
export function newPaths(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  unmatched: readonly UnmatchedPath[],
): SelectionUnlisted | null {
  const files = unmatched
    .filter((p) => p.folder !== true && insideRoot(root, p.resolved))
    .map((p) => p.resolved);
  const paths = newToListing(store, worktreeId, root, files);
  if (paths.length === 0) return null;
  return { revision: store.revisions.latest(worktreeId)?.number ?? 0, paths };
}

/**
 * Re-review wave-16 B2: whether `path`, as `UnmatchedPath.resolved` names it,
 * is in the worktree: not absolute, no segment exactly `..` (`/` or `\\`
 * separated), and it resolves under `root`. A name that only starts with two
 * dots, such as `..new.test.ts`, is in it.
 */
export function insideRoot(root: AbsolutePath, path: string): boolean {
  if (isAbsolute(path) || path.split(/[\\/]/).includes("..")) return false;
  const rel = relative(root, resolve(root, path));
  return rel !== "" && rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel);
}

/**
 * Whether `unlisted` still holds a named wait. Spec 026 D14.6 (repair wave
 * 19.5): a dormant listing holds only until the wait's own sync answered:
 * the daemon wakes the remote before it answers a wait on a test-relevant
 * path, and writes the summary that ends `dormant` first, so a listing still
 * dormant then is one this wait did not wake, which never comes unasked.
 */
export function unlistedHolds(unlisted: SelectionUnlisted | undefined, synced: boolean): boolean {
  if (unlisted === undefined) return false;
  return unlisted.dormant !== true || !synced;
}

/** What a named wait that returned with a daemon reads its time so far from (`withUnlisted`). */
export interface UnlistedClock {
  readonly store: Store;
  readonly worktreeId: WorktreeId;
  readonly record: DaemonRecord | null;
  readonly now: EpochMs;
  /** The wait's own time so far, in ms. */
  readonly elapsed: () => number;
}

/**
 * `selection` as a named wait returns it while a listing that is not done
 * holds it: its list partial (row 011-401) and, with `clock`, the time so
 * far, since `record`'s daemon started or the revision was recorded, at
 * least the wait's own. Without `clock`, no daemon held the worktree.
 */
export function withUnlisted(selection: NamedSelection, clock?: UnlistedClock): NamedSelection {
  const { unlisted } = selection;
  if (unlisted === undefined) return selection;
  // A new path waits for a revision not recorded yet.
  const partial = selection.partial ?? {
    revision: unlisted.paths === undefined ? unlisted.revision : null,
  };
  if (clock === undefined) return { ...selection, partial };
  const { store, worktreeId, record, now } = clock;
  const since =
    unlisted.paths !== undefined
      ? undefined
      : unlisted.revision === null
        ? record?.startedAt
        : store.revisions.get(worktreeId, unlisted.revision)?.createdAt;
  const waited = clock.elapsed();
  const forMs = since === undefined ? waited : Math.max(waited, now - since);
  return { ...selection, partial, unlisted: { ...unlisted, forMs } };
}

/**
 * `Squeal is still starting here (62 s); wait again with the same command`,
 * or for a revision `Squeal has not listed revision 5 here yet (3 s); …`.
 * Without the time, a snapshot's or a wait's that found no daemon, only what
 * is not listed: no daemon may be starting.
 */
export function unlistedText({
  revision,
  paths,
  forMs,
  dormant,
  text,
  outage,
}: SelectionUnlisted): string {
  // Spec 026 D14.6: waiting again lists nothing until the remote wakes; D21.4: or a lease.
  if (dormant === true) return capitalize(text ?? DORMANT_UNLISTED);
  // Row 026-59: not still starting: the remote that would list them is refused or lost.
  if (outage !== undefined && paths === undefined) {
    const so = forMs === undefined ? "" : ` (${Math.round(forMs / 1_000)} s)`;
    return `Squeal cannot list the test files here while remote ${outage.remote} is ${outage.state}${so}; they are listed once it is ready`;
  }
  const what =
    paths !== undefined
      ? `Squeal has not listed ${paths.join(", ")} here yet`
      : revision === null
        ? forMs === undefined
          ? "Squeal has not listed the test files here yet"
          : "Squeal is still starting here"
        : `Squeal has not listed revision ${revision} here yet`;
  if (forMs === undefined) return what;
  return `${what} (${Math.round(forMs / 1_000)} s); wait again with the same command`;
}
