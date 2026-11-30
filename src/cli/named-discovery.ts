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

/**
 * Of `rels`, the paths a revision after the last listed one, up to the
 * latest, adds: a change with no old content, as the watcher records a new
 * file. Empty while no revision is listed or every one is.
 */
export function addedPaths(
  store: Store,
  worktreeId: WorktreeId,
  rels: readonly string[],
): string[] {
  const refined = readRefined(store, worktreeId);
  const latest = store.revisions.latest(worktreeId)?.number ?? 0;
  if (refined === null || rels.length === 0 || covers(refined, latest)) return [];
  const added = new Set(
    store.revisions
      .range(worktreeId, refined, latest)
      .flatMap((r) => r.changes.filter((c) => c.oldHash === null && c.newHash !== null))
      .map((c) => c.path as string),
  );
  return rels.filter((rel) => added.has(rel));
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
 * wait's that found no daemon, no step.
 */
export function discoveryText(
  unlisted: SelectionUnlisted & { readonly revision: RevisionNumber },
  paths: readonly string[],
): string {
  const names = paths.join(", ");
  const is = paths.length === 1 ? "is" : "are";
  const added = unlisted.adds ?? [];
  const adds =
    added.length === 0
      ? ""
      : `, which adds ${paths.length === 1 && added.length === 1 ? "it" : added.join(", ")}`;
  const time = unlisted.forMs === undefined ? [] : [`${Math.round(unlisted.forMs / 1_000)} s`];
  const progress = unlisted.progress === undefined ? [] : [progressText(unlisted.progress)];
  const both = [...time, ...progress];
  const shown = both.length === 0 ? "" : ` (${both.join("; ")})`;
  const step = unlisted.forMs === undefined ? "" : "; wait again with the same command";
  return `${names} ${is} pending discovery: the daemon has not yet listed revision ${unlisted.revision}${adds}${shown}${step}`;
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
