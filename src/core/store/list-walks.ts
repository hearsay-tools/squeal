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
 * beside it, in the transaction that writes both (`storeClosures`): the key
 * the walk was stored at and the hash of the list it wrote. A list whose
 * hash differs (written since without a walk, or by a release that does not
 * write this table) has no recorded walk.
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
  list_hash TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;

/** A list written with its walk: the key the walk is stored at, the list as `test_files` holds it. */
export interface ListWalk {
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly paths: readonly RelativePath[];
}

/** The hash of a list as `test_files.closure_paths` stores it (its JSON). */
export function listHash(paths: readonly RelativePath[]): string {
  return createHash("sha256").update(JSON.stringify(paths)).digest("base64");
}

/** Whether `conn`'s database holds the table. */
export function hasListWalksTable(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      LIST_WALKS_TABLE,
    ) !== null
  );
}

/**
 * Records `lists` as written by their walks; the caller holds the transaction.
 * The table is made here, never remembered: a rolled-back transaction takes it away again.
 */
export function writeListWalks(conn: Connection, lists: readonly ListWalk[], now: EpochMs): void {
  if (lists.length === 0) return;
  if (!hasListWalksTable(conn)) conn.db.exec(LIST_WALKS_TABLE_SQL);
  for (const list of lists) {
    conn.run(
      `INSERT OR REPLACE INTO ${LIST_WALKS_TABLE} (project, path, key, list_hash, recorded_at)
       VALUES (?, ?, ?, ?, ?)`,
      list.testFile.project,
      list.testFile.path,
      list.key,
      listHash(list.paths),
      now,
    );
  }
}

/** The key of the walk that wrote `list`, the stored list of `ref`; `undefined` when none is recorded for it. */
export type ListWalkKey = (ref: TestFileRef, list: readonly RelativePath[]) => CheckKey | undefined;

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
      `SELECT key, list_hash FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?`,
      ref.project,
      ref.path,
    );
    if (row === null || row.list_hash !== listHash(list)) return undefined;
    return String(row.key) as CheckKey;
  };
}
