import { createHash } from "node:crypto";
import type { EpochMs, RelativePath } from "../types/common.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { Connection } from "./connection.js";
import { connectionOf } from "./store.js";

/*
 * Row 011-489 (spec 011 C3; review 011-487-0.1.756 S1): which walk wrote the
 * shared closure list of a test file. `test_files` holds one list per test
 * file, the last worktree's; its walk sits in `test_file_imports` at the key
 * that worktree held when it wrote the list. The writer's key moves after
 * (a content re-key commits before the runner refines), and can return to an
 * older key whose walk did not write the list. So the list's walk is recorded
 * beside it, in the transaction that writes both (`storeClosures`).
 *
 * A record proves a list only while both halves still hold (review wave-151):
 * - the `test_files` row is the very write it was recorded with (its writer
 *   and time, and the hash of its list). Equal paths are no proof: a path a
 *   walk resolved and one it only tried can make the same list, so any later
 *   write, walkless or by a release that does not know this table, ends it;
 * - the walk stored at the key is the walk that wrote the list (its hash).
 *   One key keeps the first walk stored at it (`insertWalk`), and two walks
 *   can share a key (an import through a symlink resolving to another file).
 *
 * Additive, as the import-graph tables (`import-edges.ts`): made by the first
 * write, no `user_version` raise (011 C7), no key reads it.
 */

/** The table of the walk that wrote each shared list. */
export const LIST_WALKS_TABLE = "test_file_list_walks";

const LIST_WALKS_TABLE_SQL = `
CREATE TABLE ${LIST_WALKS_TABLE} (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  walk_hash TEXT NOT NULL,
  list_updated_at INTEGER NOT NULL,
  list_updated_by TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;

/**
 * A list written with its walk: the key the walk is stored at, the hash of
 * that walk (`walkHash`), and the `test_files` row as written in this transaction.
 */
export interface ListWalk {
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly walkHash: string;
  readonly paths: readonly RelativePath[];
  readonly updatedAt: EpochMs;
  readonly updatedBy: string;
}

/** The hash of a walk as `test_file_imports` stores it, inflated (`serializeImports`). */
export function walkHash(serialized: string | Uint8Array): string {
  return createHash("sha256").update(serialized).digest("base64");
}

/** Whether `conn`'s database holds the table. */
export function hasListWalksTable(conn: Connection): boolean {
  return hasTable(conn, LIST_WALKS_TABLE);
}

/**
 * Records `lists` as written by their walks, and drops the record of each of
 * `walkless`, lists written in this transaction with no walk; the caller holds
 * the transaction. The table is made here, never remembered: a rolled-back
 * transaction takes it away again.
 */
export function writeListWalks(
  conn: Connection,
  lists: readonly ListWalk[],
  walkless: readonly TestFileRef[],
  now: EpochMs,
): void {
  if (walkless.length > 0 && hasListWalksTable(conn)) {
    for (const ref of walkless) {
      conn.run(
        `DELETE FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?`,
        ref.project,
        ref.path,
      );
    }
  }
  if (lists.length === 0) return;
  if (!hasListWalksTable(conn)) conn.db.exec(LIST_WALKS_TABLE_SQL);
  for (const list of lists) {
    conn.run(
      `INSERT OR REPLACE INTO ${LIST_WALKS_TABLE}
         (project, path, key, walk_hash, list_updated_at, list_updated_by, recorded_at)
       VALUES (?, ?, ?, ?, ?, ?, ?)`,
      list.testFile.project,
      list.testFile.path,
      list.key,
      list.walkHash,
      list.updatedAt,
      list.updatedBy,
      now,
    );
  }
}

/**
 * Row 025-65, repair 2: drops the record of the walk that wrote each of
 * `refs`' lists, the walk itself at the key it names (`test_file_imports`,
 * so the next walk at that key stores its own), and `worktreeId`'s own-walk
 * record of each (below); the lists are deleted because they name a touched
 * path (`TestFileRepo.forgetNaming`). The caller holds the transaction.
 */
export function forgetListWalks(
  conn: Connection,
  refs: readonly TestFileRef[],
  worktreeId: string,
): void {
  if (hasListWalksTable(conn)) {
    const imports = hasTable(conn, "test_file_imports");
    for (const ref of refs) {
      if (imports) {
        conn.run(
          `DELETE FROM test_file_imports WHERE project = ? AND path = ? AND key IN
             (SELECT key FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?)`,
          ref.project,
          ref.path,
          ref.project,
          ref.path,
        );
      }
      conn.run(
        `DELETE FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?`,
        ref.project,
        ref.path,
      );
    }
  }
  if (!hasOwnWalksTable(conn)) return;
  for (const ref of refs) {
    conn.run(
      `DELETE FROM ${OWN_WALKS_TABLE} WHERE worktree_id = ? AND project = ? AND path = ?`,
      worktreeId,
      ref.project,
      ref.path,
    );
  }
}

function hasTable(conn: Connection, name: string): boolean {
  return (
    conn.get("SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?", name) !==
    null
  );
}

/** The walk recorded as having written a list: its key and hash. */
export interface RecordedWalk {
  readonly key: CheckKey;
  readonly walkHash: string;
}

/**
 * The walk that wrote `list`, the stored list of `ref`; `undefined` when the
 * shared row is not the write the record was made with.
 */
export type ListWalkKey = (
  ref: TestFileRef,
  list: readonly RelativePath[],
) => RecordedWalk | undefined;

/** The store's recorded list walks; `undefined` throughout without the table or a real store. */
export function listWalkKeys(store: Store): ListWalkKey {
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return () => undefined;
  }
  if (!hasListWalksTable(conn)) return () => undefined;
  return (ref, list) => {
    const row = conn.get(
      `SELECT w.key, w.walk_hash FROM ${LIST_WALKS_TABLE} w
       JOIN test_files f ON f.project = w.project AND f.path = w.path
       WHERE w.project = ? AND w.path = ?
         AND f.updated_at = w.list_updated_at AND f.updated_by IS w.list_updated_by
         AND f.closure_paths = ?`,
      ref.project,
      ref.path,
      JSON.stringify(list),
    );
    if (row === null) return undefined;
    return { key: String(row.key) as CheckKey, walkHash: String(row.walk_hash) };
  };
}

/*
 * Row 025-49 (spec 025 D13): a list this worktree's own walk returned
 * unchanged. A start walks a stored list `listTrust` does not prove (a path
 * absent here that the writing walk resolved, or no writing walk stored),
 * and on Squeal's own repository the walk returned the same list, with the
 * same paths absent, at every start (`025-performance/research/restart-profile.md`).
 * So a start walk that returns the list stored before it is recorded here,
 * for this worktree only: the key it was keyed at and its view (the
 * project's environment and every listed path's hash or absence,
 * `walk-view.ts`). The record proves the list only while the shared row is
 * still this worktree's write (`updated_by`), so a list another worktree or
 * branch wrote, equal or not, is proven only by row 011-487's rule.
 *
 * Additive, as `test_file_list_walks`: made by the first write, no
 * `user_version` raise (011 C7), no key reads it. A store without it (an
 * earlier release) proves nothing this way.
 */

/** The table of the lists a worktree's own walk returned unchanged. */
export const OWN_WALKS_TABLE = "test_file_own_walks";

const OWN_WALKS_TABLE_SQL = `
CREATE TABLE ${OWN_WALKS_TABLE} (
  worktree_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  view TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, project, path)
) STRICT, WITHOUT ROWID;
`;

/** A walk in this worktree that returned the list stored before it: its key and view. */
export interface OwnWalk {
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly view: string;
}

function hasOwnWalksTable(conn: Connection): boolean {
  return hasTable(conn, OWN_WALKS_TABLE);
}

/**
 * Records `walks` for `worktreeId` and drops its record of each of `dropped`,
 * lists its walks changed or could not tie to a view; the caller holds the
 * transaction that writes the shared rows, so a rolled-back write records
 * nothing. Records of removed worktrees go with the first write.
 */
export function writeOwnWalks(
  conn: Connection,
  worktreeId: string,
  walks: readonly OwnWalk[],
  dropped: readonly TestFileRef[],
  now: EpochMs,
): void {
  const exists = hasOwnWalksTable(conn);
  if (exists) {
    for (const ref of dropped) {
      conn.run(
        `DELETE FROM ${OWN_WALKS_TABLE} WHERE worktree_id = ? AND project = ? AND path = ?`,
        worktreeId,
        ref.project,
        ref.path,
      );
    }
  }
  if (walks.length === 0) return;
  if (exists) {
    conn.run(`DELETE FROM ${OWN_WALKS_TABLE} WHERE worktree_id NOT IN (SELECT id FROM worktrees)`);
  } else conn.db.exec(OWN_WALKS_TABLE_SQL);
  for (const walk of walks) {
    conn.run(
      `INSERT OR REPLACE INTO ${OWN_WALKS_TABLE}
         (worktree_id, project, path, key, view, recorded_at)
       VALUES (?, ?, ?, ?, ?, ?)`,
      worktreeId,
      walk.testFile.project,
      walk.testFile.path,
      walk.key,
      walk.view,
      now,
    );
  }
}

/** This worktree's record of `ref`'s list: its key and view; `undefined` when none holds. */
export type OwnWalkOf = (ref: TestFileRef) => { key: CheckKey; view: string } | undefined;

/**
 * The store's records for `worktreeId`, each only while the shared row of its
 * test file is that worktree's write; `undefined` throughout without the
 * table or a real store.
 */
export function ownWalks(store: Store, worktreeId: string): OwnWalkOf {
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return () => undefined;
  }
  if (!hasOwnWalksTable(conn)) return () => undefined;
  return (ref) => {
    const row = conn.get(
      `SELECT w.key, w.view FROM ${OWN_WALKS_TABLE} w
       JOIN test_files f ON f.project = w.project AND f.path = w.path
       WHERE w.worktree_id = ? AND w.project = ? AND w.path = ? AND f.updated_by IS w.worktree_id`,
      worktreeId,
      ref.project,
      ref.path,
    );
    if (row === null) return undefined;
    return { key: String(row.key) as CheckKey, view: String(row.view) };
  };
}
