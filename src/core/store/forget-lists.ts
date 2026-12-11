import type { RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { Connection } from "./connection.js";
import { LIST_PACKAGES_TABLE } from "./list-packages.js";
import { LIST_WALKS_TABLE, OWN_WALKS_TABLE } from "./list-walks.js";
import { connectionOf } from "./store.js";

/*
 * Row 025-65, repair 2 (the human, 2026-12-11: "Delete records instead"): a
 * start that finds a path touched (`touchedUnchanged`) deletes every stored
 * record naming it, in the transaction that stores its new stat
 * (`WorktreeKeys.reconcile`), so no later process trusts a record a walk may
 * have written from other bytes. For each stored list naming one of the
 * paths, in every worktree's view since the list is shared:
 *
 * - the list (`test_files`);
 * - its package view (row 025-59, `test_file_list_package_views`);
 * - its recorded walk (row 011-489, `test_file_list_walks`) and that walk at
 *   the key it names (rows 023-46, 011-487, `test_file_imports`), so the
 *   next walk at that key stores its own (`writeImportGraph` keeps the
 *   first walk at a key); a walk at another key proves no list and stays;
 * - this worktree's own-walk record (row 025-49, `test_file_own_walks`);
 *   another worktree's proves a list only while that worktree wrote it.
 *
 * The lookup by input path: `closure_paths` is the list as JSON
 * (`JSON.stringify` of the paths), so a list naming a path holds that
 * path's own JSON text, quotes included. Up to `PER_PATH_TESTS` paths, one
 * query keeps the rows whose text contains one (`instr`, one scan of
 * `test_files`, no JSON parse); beyond, every list is read once. Either way
 * each candidate's list is parsed and must name the path exactly: an
 * escaped quote inside another path can hold the same text.
 *
 * Outside the store repositories, and called through `WorktreeKeys`'s hook,
 * so the key-format alarm's bundle holds none of it: no validity case runs
 * a start that finds a touch (review 025-w20-r2 N3).
 */

/**
 * Above this many paths, one read of every list beats an `instr` test per
 * path per row: four paths' tests cost what one read of every list does,
 * timed on 1,072 and 2,790 lists of 290 paths (`tasks/025-65-notes.md`).
 */
const PER_PATH_TESTS = 4;

/**
 * Deletes every stored list naming one of `paths`, with its records (above);
 * the caller holds the transaction. Returns the lists' test files. With no
 * `paths`, or a store `openStore` did not open, none, and no query runs.
 */
export function forgetListsNaming(
  store: Store,
  paths: readonly RelativePath[],
  worktreeId: WorktreeId,
): TestFileRef[] {
  if (paths.length === 0) return [];
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return [];
  }
  const refs = listsNaming(conn, paths);
  for (const ref of refs) {
    const key = [ref.project, ref.path] as const;
    conn.run("DELETE FROM test_files WHERE project = ? AND path = ?", ...key);
    if (has(conn, LIST_PACKAGES_TABLE)) {
      conn.run(`DELETE FROM ${LIST_PACKAGES_TABLE} WHERE project = ? AND path = ?`, ...key);
    }
    if (has(conn, LIST_WALKS_TABLE)) {
      if (has(conn, "test_file_imports")) {
        conn.run(
          `DELETE FROM test_file_imports WHERE project = ? AND path = ? AND key IN
             (SELECT key FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?)`,
          ...key,
          ...key,
        );
      }
      conn.run(`DELETE FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?`, ...key);
    }
    if (has(conn, OWN_WALKS_TABLE)) {
      conn.run(
        `DELETE FROM ${OWN_WALKS_TABLE} WHERE worktree_id = ? AND project = ? AND path = ?`,
        worktreeId,
        ...key,
      );
    }
  }
  return refs;
}

/** The test files whose stored list names one of `paths` (the lookup above). */
function listsNaming(conn: Connection, paths: readonly RelativePath[]): TestFileRef[] {
  const wanted = new Set(paths);
  const rows =
    paths.length <= PER_PATH_TESTS
      ? conn.all(
          `SELECT project, path, closure_paths FROM test_files
           WHERE ${paths.map(() => "instr(closure_paths, ?) > 0").join(" OR ")}`,
          ...paths.map((path) => JSON.stringify(path)),
        )
      : conn.all("SELECT project, path, closure_paths FROM test_files");
  const refs: TestFileRef[] = [];
  for (const row of rows) {
    const list: unknown = JSON.parse(String(row.closure_paths));
    if (Array.isArray(list) && list.some((path) => wanted.has(path as RelativePath))) {
      refs.push({ project: String(row.project), path: String(row.path) });
    }
  }
  return refs;
}

function has(conn: Connection, table: string): boolean {
  return (
    conn.get("SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?", table) !==
    null
  );
}
