import { existsSync, rmSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import type { PruneOptions, PruneReport, WorktreeRepo } from "../types/store.js";
import { num, str } from "./codec.js";
import type { Connection } from "./connection.js";
import { removeListingViews } from "./listing-views.js";
import { emptyLoadedModules } from "./loaded-modules.js";
import type { StorePaths } from "./paths.js";
import { dropImports } from "./prune-imports.js";
import {
  DAY_MS,
  DELETE_BATCH,
  EVICTION_BATCH,
  keptRuns,
  LIVE_KEYS,
  PRUNABLE,
  UNPROTECTED,
  UNREFERENCED_RUN,
} from "./prune-rules.js";
import {
  dropEndedCheckpoints,
  dropOrphanTexts,
  dropUnusedChecks,
  keptTexts,
  PRUNABLE_BY_KEY,
} from "./prune-unused.js";
import { vacuum } from "./prune-vacuum.js";
import { expireReplaced, readReplaced } from "./repos/replaced.js";
import { dropFallenUnknownRuns, hasFallenUnknownRuns } from "./repos/unknown-runs.js";
import { WORKTREE_SCOPED_TABLES } from "./repos/worktrees.js";

/* Spec 001 D8 (row 011-160): the rules are in `prune-rules.ts`. */

/**
 * One write transaction of a prune (spec 021 D3); one that gave up on a busy
 * store is run again. Row 025-10: a slice that returns `false` took no write
 * lock or wrote nothing, so its driver goes on after one event-loop turn
 * instead of the pause a write earns (`SlicedPrune`); any other value,
 * nothing included, is counted as a write.
 */
export type PruneSlice = () => unknown;

/** What a prune removed so far, filled in as its slices run. */
export interface PruneCounts {
  resultsRemoved: number;
  runsRemoved: number;
  checkpointsRemoved: number;
  checksRemoved: number;
  worktreesRemoved: number;
}

export function prune(
  conn: Connection,
  worktrees: WorktreeRepo,
  paths: StorePaths,
  options: PruneOptions,
): PruneReport {
  const counts = noneRemoved();
  for (const slice of pruneSlices(conn, worktrees, paths, options, counts)) slice();
  return pruneReport(conn, counts);
}

export function noneRemoved(): PruneCounts {
  return {
    resultsRemoved: 0,
    runsRemoved: 0,
    checkpointsRemoved: 0,
    checksRemoved: 0,
    worktreesRemoved: 0,
  };
}

/** The report of a prune whose slices all ran. */
export function pruneReport(conn: Connection, counts: PruneCounts): PruneReport {
  return {
    ...counts,
    bytesAfter: pragmaNumber(conn, "page_count") * pragmaNumber(conn, "page_size"),
  };
}

/**
 * Spec 021 D3 (row 021-09): the prune as slices, each one write transaction
 * of at most `DELETE_BATCH` rows or about `VACUUM_SLICE_MS` of vacuum, so its driver can
 * leave the lock free between them (the daemon's `SlicedPrune`). Each slice
 * is yielded before it runs, and what follows is read once it ran, so its
 * driver asks for the next only after it succeeded. Rows a slice deletes
 * are tested again under the lock. Row 021-33: the `checks`, `checkpoints`,
 * failure-text and loaded-list rows are found by a read outside the write
 * lock and deleted by key (`deleteByKey`); the two expiry steps stay one
 * short transaction each, of a meta row.
 */
export function* pruneSlices(
  conn: Connection,
  worktrees: WorktreeRepo,
  paths: StorePaths,
  options: PruneOptions,
  counts: PruneCounts,
): Generator<PruneSlice, void, undefined> {
  const cutoff = options.now - options.retentionDays * DAY_MS;

  for (const worktree of worktrees.list()) {
    if (!isGone(worktree.root)) continue;
    yield* removeWorktree(conn, worktrees, worktree, counts);
  }

  // Row 011-77 (011 C7 as amended 2026-10-21): an expired replaced failure first, so its run,
  // log and text go in this pass. Row 025-10: each expiry is read first, outside the write lock,
  // and written only when it may drop something.
  yield* writeIf(
    conn,
    () => readReplaced(conn).some((entry) => entry.provenance.recordedAt < cutoff),
    () => expireReplaced(conn, cutoff),
  );
  // Row 011-108: a record whose UNKNOWN no longer stands keeps its run no longer.
  // Review 0.1.631 B2: only a fallen record is due; a standing one writes nothing.
  yield* writeIf(
    conn,
    () => hasFallenUnknownRuns(conn),
    () => dropFallenUnknownRuns(conn),
  );

  yield* dropPrunable(conn, cutoff, counts);

  if (options.maxSizeMb !== null) {
    yield* evictToCap(conn, options.maxSizeMb * 1024 * 1024, counts);
  }

  // Spec 022 D3 (amended 2026-11-21): lists an older release stored go, every one.
  yield* emptyLoadedModules(conn);

  yield* dropRuns(conn, paths, cutoff, counts);

  // Same rule as runs, plus: a checkpoint stays while a kept run is one of its tiers.
  yield* dropEndedCheckpoints(conn, cutoff, counts);
  yield* dropUnusedChecks(conn, counts);
  // Row 018-85: expired imports nothing uses, and gone worktrees' re-keys.
  yield* dropImports(conn, cutoff);

  yield* vacuum(conn);
}

/**
 * Row 025-10: a read slice that asks `needed`, outside the write lock, then,
 * only when it said yes, a write slice that runs `write` in one transaction.
 * `write` decides again under the lock; the read only spares a store with
 * nothing to expire its write lock and pause.
 */
function* writeIf(
  conn: Connection,
  needed: () => boolean,
  write: () => number,
): Generator<PruneSlice, void, undefined> {
  let due = false;
  yield () => {
    due = conn.read(needed);
    return false;
  };
  if (due) yield () => conn.transaction(write) > 0;
}

/** A worktree whose root has no `.git` entry any more (spec 001 D8). */
function isGone(root: string): boolean {
  return !existsSync(join(root, ".git"));
}

/** The column a batch of each worktree table's rows is chosen by; `rowid` unless listed. */
const BATCH_KEYS: Partial<Record<(typeof WORKTREE_SCOPED_TABLES)[number], string>> = {
  // `WITHOUT ROWID`, keyed by `(worktree_id, path)`.
  file_hashes: "path",
};

/**
 * A removed worktree's rows, `DELETE_BATCH` per slice and table, then its
 * registration and the rest in `WorktreeRepo.remove`. Each slice tests the
 * root again, so a worktree made again at the root meanwhile keeps its rows.
 */
function* removeWorktree(
  conn: Connection,
  worktrees: WorktreeRepo,
  worktree: { readonly id: string; readonly root: string },
  counts: PruneCounts,
): Generator<PruneSlice, void, undefined> {
  for (const table of WORKTREE_SCOPED_TABLES) {
    const key = BATCH_KEYS[table] ?? "rowid";
    let removed = DELETE_BATCH;
    while (removed === DELETE_BATCH) {
      removed = 0;
      yield () => {
        if (!isGone(worktree.root)) return false;
        // Plain `?` placeholders: Node 22.19's node:sqlite refuses a reused `?1`
        // ("column index out of range"); 22.19 is the Node floor and CI's pin.
        removed = conn.transaction(() =>
          conn.run(
            `DELETE FROM ${table} WHERE worktree_id = ? AND ${key} IN (
               SELECT ${key} FROM ${table} WHERE worktree_id = ? LIMIT ?)`,
            worktree.id,
            worktree.id,
            DELETE_BATCH,
          ),
        );
        return removed > 0;
      };
    }
  }
  yield () => {
    if (!isGone(worktree.root)) return;
    // Row 025-58: an additive per-worktree table, here rather than in `remove`, so the
    // key-format alarm's bundle holds none of it (no validity case records a listing).
    removeListingViews(conn, worktree.id);
    worktrees.remove(worktree.id);
    counts.worktreesRemoved++;
  };
}

/**
 * The runs nothing names, with their logs: a removed worktree's at once, a
 * live worktree's once ended before the cutoff. A removed worktree's run
 * that a kept result names stays until that result expires (row 011-160).
 * Read first, then deleted `DELETE_BATCH` per slice, each run tested again.
 */
function* dropRuns(
  conn: Connection,
  paths: StorePaths,
  cutoff: number,
  counts: PruneCounts,
): Generator<PruneSlice, void, undefined> {
  const DROPPABLE = `${UNREFERENCED_RUN}
    AND (worktree_id NOT IN (SELECT id FROM worktrees)
         OR (end_state IS NOT NULL AND coalesce(ended_at, started_at) < ?))`;
  const ids = conn
    .read(() => conn.all(`SELECT id FROM runs WHERE ${DROPPABLE}`, keptRuns(conn), cutoff))
    .map((row) => str(row, "id"));
  for (let at = 0; at < ids.length; at += DELETE_BATCH) {
    const batch = JSON.stringify(ids.slice(at, at + DELETE_BATCH));
    yield () => {
      const dropped = conn.transaction(() =>
        conn.all(
          `DELETE FROM runs WHERE id IN (SELECT value FROM json_each(?)) AND ${DROPPABLE}
           RETURNING log_dir`,
          batch,
          keptRuns(conn),
          cutoff,
        ),
      );
      for (const row of dropped) removeRunLog(paths, str(row, "log_dir"));
      counts.runsRemoved += dropped.length;
      return dropped.length > 0;
    };
  }
}

/**
 * Deletes what no rule keeps in batches of `DELETE_BATCH`: the row ids come
 * from one read, which takes no lock in WAL, and each batch re-tests its rows
 * under the write lock, so a key that became live meanwhile keeps its result.
 */
function* dropPrunable(
  conn: Connection,
  cutoff: number,
  counts: PruneCounts,
): Generator<PruneSlice, void, undefined> {
  const ids = conn
    .read(() => conn.all(`SELECT rowid AS id FROM results WHERE ${PRUNABLE}`, cutoff))
    .map((row) => num(row, "id"));
  for (let at = 0; at < ids.length; at += DELETE_BATCH) {
    const batch = JSON.stringify(ids.slice(at, at + DELETE_BATCH));
    yield () => {
      const n = conn.transaction(() =>
        conn.run(
          `DELETE FROM results WHERE rowid IN (SELECT value FROM json_each(?)) AND ${PRUNABLE_BY_KEY}`,
          batch,
          cutoff,
        ),
      );
      counts.resultsRemoved += n;
      return n > 0;
    };
  }
  yield* dropOrphanTexts(conn);
}

/**
 * The size-cap backstop. Evicts least recently used results first: those
 * no rule keeps, then the newest main-worktree results that no live worktree
 * uses. Results under a live key are never evicted, because known states
 * rest on them. Adds what it removed to `counts`.
 */
function* evictToCap(
  conn: Connection,
  capBytes: number,
  counts: PruneCounts,
): Generator<PruneSlice, void, undefined> {
  const tiers = [UNPROTECTED, `key NOT IN (${LIVE_KEYS})`];
  for (const tier of tiers) {
    while (usedBytes(conn) > capBytes) {
      let batch = 0;
      yield () => {
        batch = conn.transaction(() => {
          const n = conn.run(
            `DELETE FROM results WHERE rowid IN (
               SELECT rowid FROM results WHERE ${tier} ORDER BY last_used_at, rowid LIMIT ?)`,
            EVICTION_BATCH,
          );
          dropOrphanFailureTexts(conn);
          return n;
        });
        counts.resultsRemoved += batch;
        return batch > 0;
      };
      if (batch === 0) break;
    }
  }
}

/** Texts no result and no kept replaced failure names; inside the caller's transaction. */
function dropOrphanFailureTexts(conn: Connection): void {
  conn.run(
    `DELETE FROM failure_texts
     WHERE id NOT IN (SELECT failure_id FROM results WHERE failure_id IS NOT NULL)
       AND id NOT IN (SELECT value FROM json_each(?))`,
    keptTexts(conn),
  );
}

function usedBytes(conn: Connection): number {
  const pages = pragmaNumber(conn, "page_count") - pragmaNumber(conn, "freelist_count");
  return pages * pragmaNumber(conn, "page_size");
}

function pragmaNumber(conn: Connection, name: string): number {
  const row = conn.get(`PRAGMA ${name}`);
  if (row === null) throw new Error(`squeal store: PRAGMA ${name} returned nothing`);
  return num(row, name);
}

/**
 * Spec 001 D1: run output is "pruned with them". Only directories inside
 * `<store>/runs/` are deleted, whatever a run row says.
 */
function removeRunLog(paths: StorePaths, logDir: string): void {
  const runsDir = resolve(paths.runsDir);
  const target = resolve(logDir);
  if (target.startsWith(runsDir + sep)) rmSync(target, { recursive: true, force: true });
}
