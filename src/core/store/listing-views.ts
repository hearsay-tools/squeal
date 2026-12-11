import type { EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { Store } from "../types/store.js";
import type { Connection } from "./connection.js";
import { connectionOf } from "./store.js";

/*
 * Row 025-58, rebuilt on row 025-65's rule (the human, 2026-12-11: "Folder
 * fix: Rebuild on the new rule"): this worktree's record of each directory a
 * stored list names as a listing (`data/`), and of every directory such a
 * listing's path resolves through (`./`, then each component down to it;
 * review 025-58-r3 B1), as the start's reconciliation last read it: the
 * directory's stat identity (mtime, ctime, inode, in nanoseconds) and, for a
 * listing, its view (`listing-view.ts`). It is to a listing what the stat
 * cache (`file_hashes`) is to a file: read before any walk of the start, so a
 * walk view certifies what stood before the walk, and compared at the next
 * start, where a moved identity is a touch (`StartListings.check`).
 *
 * A row's `identity` is `NULL` while it is pending: a list naming the
 * directory was written, and no start has read it yet. `trusted` is 0 for a
 * racy read (the directory changed within `RACY_WINDOW_MS` of it), which the
 * next start counts as touched. `listed` is 1 where a list names the path
 * as a listing, 0 for a component only, whose view is never read. `view` is
 * `NULL` for a component, before a listing's first read, and where the
 * reader declined. A shared component has one row.
 *
 * A table without `listed` was made by an unreleased candidate
 * (`cand/025-58r3`): it is read as none, and the first write replaces it.
 *
 * Additive, as `test_file_own_walks` (`list-walks.ts`): made by the first
 * write, no `user_version` raise (011 C7), no key reads it. Its rows go with
 * their worktree (`WorktreeRepo.remove`).
 */

/** The table of this worktree's listed directories as its last start read them. */
export const LISTING_VIEWS_TABLE = "worktree_listing_views";

const LISTING_VIEWS_TABLE_SQL = `
CREATE TABLE ${LISTING_VIEWS_TABLE} (
  worktree_id TEXT NOT NULL,
  path TEXT NOT NULL,
  identity TEXT,
  trusted INTEGER NOT NULL,
  listed INTEGER NOT NULL,
  view TEXT,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, path)
) STRICT, WITHOUT ROWID;
`;

/** One listed directory as recorded: `identity` `null` while pending, never read at a start. */
export interface ListingRecord {
  /** The listing path, as lists name it (`data/`, `./`). */
  readonly path: RelativePath;
  readonly identity: string | null;
  /** False for a racy read: the next start counts it as touched. */
  readonly trusted: boolean;
  /** True where a list names the path as a listing; false for a component only. */
  readonly listed: boolean;
  readonly view: string | null;
}

/** `none`, this table (`current`), or one an unreleased candidate made without `listed` (`old`). */
function tableState(conn: Connection): "none" | "current" | "old" {
  const row = conn.get(
    "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?",
    LISTING_VIEWS_TABLE,
  );
  if (row === null) return "none";
  return /\blisted\b/.test(String(row.sql)) ? "current" : "old";
}

/** The connection of a store `openStore` opened; `undefined` for a test's wrapper, which keeps none. */
export function listingConnection(store: Store): Connection | undefined {
  try {
    return connectionOf(store);
  } catch {
    return undefined;
  }
}

/** `worktreeId`'s records, by path; none without the table. One query. */
export function readListingViews(
  conn: Connection,
  worktreeId: WorktreeId,
): Map<RelativePath, ListingRecord> {
  const records = new Map<RelativePath, ListingRecord>();
  if (tableState(conn) !== "current") return records;
  for (const row of conn.all(
    `SELECT path, identity, trusted, listed, view FROM ${LISTING_VIEWS_TABLE} WHERE worktree_id = ?`,
    worktreeId,
  )) {
    const path = String(row.path) as RelativePath;
    records.set(path, {
      path,
      identity: row.identity === null ? null : String(row.identity),
      trusted: Number(row.trusted) === 1,
      listed: Number(row.listed) === 1,
      view: row.view === null ? null : String(row.view),
    });
  }
  return records;
}

/** Writes `records` as `worktreeId`'s, inside the caller's transaction; the first write makes the table (and drops an `old` one). */
export function writeListingViews(
  conn: Connection,
  worktreeId: WorktreeId,
  records: readonly ListingRecord[],
  at: EpochMs,
): void {
  if (records.length === 0) return;
  const state = tableState(conn);
  if (state === "old") conn.db.exec(`DROP TABLE ${LISTING_VIEWS_TABLE}`);
  if (state !== "current") conn.db.exec(LISTING_VIEWS_TABLE_SQL);
  for (const record of records) {
    conn.run(
      `INSERT OR REPLACE INTO ${LISTING_VIEWS_TABLE}
         (worktree_id, path, identity, trusted, listed, view, recorded_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
      worktreeId,
      record.path,
      record.identity,
      record.trusted ? 1 : 0,
      record.listed ? 1 : 0,
      record.view,
      at,
    );
  }
}

/** Deletes `worktreeId`'s records, as its worktree goes (`WorktreeRepo.remove`). */
export function removeListingViews(conn: Connection, worktreeId: WorktreeId): void {
  if (tableState(conn) !== "none")
    conn.run(`DELETE FROM ${LISTING_VIEWS_TABLE} WHERE worktree_id = ?`, worktreeId);
}
