import { covers, readRefined } from "../core/scheduler/refined.js";
import { plural } from "../core/text.js";
import type { RevisionNumber, WorktreeId } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import type { SelectionUnlisted } from "./named-listing.js";
import type { NamedSelection } from "./named-selection.js";

/*
 * Row 011-443 (gh-142; 011 C6, C15): a named path that selects nothing while
 * the daemon has not listed the revision is pending discovery, never a path
 * no closure holds: the revision may add it, or the test files that read it.
 * Its text and JSON say which revision, whether it adds the path, and what
 * the listing has done so far; once the revision is listed, a path that
 * still selects nothing reads as before.
 */

/** The listing's progress so far, as `SelectionUnlisted.progress`. */
export interface DiscoveryProgress {
  /** Test files listed in this worktree so far. */
  readonly listed: number;
  /** Of them, queued for a run. */
  readonly queued: number;
  /** Of them, running. */
  readonly running: number;
}

/** The progress `rows`, the worktree's key rows, show. */
export function progressOf(rows: readonly TestFileKeyRecord[]): DiscoveryProgress {
  const count = (phase: string) => rows.filter((row) => row.pending === phase).length;
  return { listed: rows.length, queued: count("queued"), running: count("running") };
}

/** A named path a revision not listed yet adds, and that revision. */
export interface AddedPath {
  readonly path: string;
  /** The pending revision that adds it, the latest one when several do. */
  readonly revision: RevisionNumber;
}

/**
 * Of `rels`, the paths a revision after the last listed one, up to the
 * latest, adds (a change with no old content, as the watcher records a new
 * file), each with the revision that adds it: with several revisions
 * pending, not necessarily the latest (review 0.1.677 S1). Empty while no
 * revision is listed or every one is.
 */
export function addedPaths(
  store: Store,
  worktreeId: WorktreeId,
  rels: readonly string[],
): AddedPath[] {
  const refined = readRefined(store, worktreeId);
  const latest = store.revisions.latest(worktreeId)?.number ?? 0;
  if (refined === null || rels.length === 0 || covers(refined, latest)) return [];
  const added = new Map<string, RevisionNumber>();
  for (const r of store.revisions.range(worktreeId, refined, latest)) {
    for (const c of r.changes) {
      if (c.oldHash === null && c.newHash !== null) added.set(c.path, r.number);
    }
  }
  return rels.flatMap((rel) => {
    const revision = added.get(rel);
    return revision === undefined ? [] : [{ path: rel, revision }];
  });
}

/** The named paths pending discovery (`NamedPath.kind`), in their order. */
export function pendingPaths(selection: Pick<NamedSelection, "paths">): string[] {
  return selection.paths.filter((p) => p.kind === "pending-discovery").map((p) => p.path);
}

/**
 * Whether `unlisted` reads as pending discovery in the text: a revision not
 * listed yet, not a daemon still starting, a dormant remote, a remote
 * outage or a path new to a done listing, which keep their own lines.
 */
export function discoveryHeld(
  unlisted: SelectionUnlisted | undefined,
): unlisted is SelectionUnlisted & { readonly revision: RevisionNumber } {
  return (
    unlisted !== undefined &&
    unlisted.revision !== null &&
    unlisted.paths === undefined &&
    unlisted.dormant !== true &&
    unlisted.outage === undefined
  );
}

/**
 * `src/new.test.ts is pending discovery: the daemon has not yet listed
 * revision 5, which adds it (3 s; 2 test files listed so far, 1 queued);
 * wait again with the same command`. Without the time, a snapshot's or a
 * wait's that found no daemon, no step. An addition by an earlier pending
 * revision names its own: `listed revision 6; revision 5 adds it`.
 */
export function discoveryText(
  unlisted: SelectionUnlisted & { readonly revision: RevisionNumber },
  paths: readonly string[],
): string {
  const names = paths.join(", ");
  const is = paths.length === 1 ? "is" : "are";
  const adds = addsText(unlisted.revision, unlisted.addedAt ?? [], paths.length);
  const time = unlisted.forMs === undefined ? [] : [`${Math.round(unlisted.forMs / 1_000)} s`];
  const progress = unlisted.progress === undefined ? [] : [progressText(unlisted.progress)];
  const both = [...time, ...progress];
  const shown = both.length === 0 ? "" : ` (${both.join("; ")})`;
  const step = unlisted.forMs === undefined ? "" : "; wait again with the same command";
  return `${names} ${is} pending discovery: the daemon has not yet listed revision ${unlisted.revision}${adds}${shown}${step}`;
}

/**
 * `, which adds it` when the listing target adds every one of `added`;
 * else `; revision 5 adds it`, one part per adding revision, in order.
 */
function addsText(target: RevisionNumber, added: readonly AddedPath[], named: number): string {
  if (added.length === 0) return "";
  const pathsOf = (list: readonly AddedPath[]) =>
    named === 1 && added.length === 1 ? "it" : list.map((a) => a.path).join(", ");
  if (added.every((a) => a.revision === target)) return `, which adds ${pathsOf(added)}`;
  const revisions = [...new Set(added.map((a) => a.revision))].sort((x, y) => x - y);
  const parts = revisions.map(
    (r) => `revision ${r} adds ${pathsOf(added.filter((a) => a.revision === r))}`,
  );
  return `; ${parts.join(", ")}`;
}

/** `2 test files listed so far, 1 queued and 1 running`, or `no test file listed yet`. */
export function progressText({ listed, queued, running }: DiscoveryProgress): string {
  if (listed === 0) return "no test file listed yet";
  const phases = [
    ...(queued > 0 ? [`${queued} queued`] : []),
    ...(running > 0 ? [`${running} running`] : []),
  ];
  return [`${plural(listed, "test file")} listed so far`, phases.join(" and ")]
    .filter((t) => t !== "")
    .join(", ");
}
