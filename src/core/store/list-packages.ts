import type { EpochMs } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { PackageImport, RunnerClosure, RunnerPackages } from "../types/runner.js";
import type { Store } from "../types/store.js";
import type { TestFileRecord } from "../types/store-records.js";
import type { Connection } from "./connection.js";
import { connectionOf } from "./store.js";

/*
 * Row 025-59 (spec 025 D22, was row 026-69;
 * `025-performance/research/start-recheck-misses.md`): the packages of the
 * walk that wrote a shared `test_files` list. Where packages are keyed per
 * test file (`dependencies.ts`, task 001-105), a closure without them keys by
 * the whole installed fingerprint, so a start that keyed a stored list
 * missed every such file's result and walked it again to find its packages.
 *
 * The packages are written in the transaction that writes the list
 * (`storeClosures`), and read only while the `test_files` row is that very
 * write: its writer, its time and its list. Any later write of the row,
 * walkless, by another worktree or by a release that does not know this
 * table, ends them, and the list keys by the whole fingerprint as before.
 * The packages themselves are stored, not the segment they key to: the key
 * resolves them through this worktree's install at each keying, so a
 * lockfile or install change still moves it.
 *
 * Additive, as `test_file_list_walks` (`list-walks.ts`): made by the first
 * write, no `user_version` raise and no column on `test_files` (011 C7). A
 * store without it (an earlier release's) gives no packages.
 */

/** The table of the packages each shared list was walked with. */
export const LIST_PACKAGES_TABLE = "test_file_list_packages";

const LIST_PACKAGES_TABLE_SQL = `
CREATE TABLE ${LIST_PACKAGES_TABLE} (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  packages TEXT NOT NULL,
  list_updated_at INTEGER NOT NULL,
  list_updated_by TEXT NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;

/** A list as `storeClosures` writes it: its row's writer and time, and its walk's packages. */
export interface ListPackages {
  readonly testFile: TestFileRef;
  /** Absent: the closure carries none, and any earlier record of the row goes. */
  readonly packages: RunnerPackages | undefined;
  readonly updatedAt: EpochMs;
  readonly updatedBy: string;
}

function hasListPackagesTable(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      LIST_PACKAGES_TABLE,
    ) !== null
  );
}

/**
 * Records each of `lists`' packages beside the row written in this
 * transaction, and drops the record of each written without packages; the
 * caller holds the transaction, so a rolled-back write records nothing and
 * takes a table made here away again.
 */
export function writeListPackages(conn: Connection, lists: readonly ListPackages[]): void {
  let exists = hasListPackagesTable(conn);
  for (const list of lists) {
    if (list.packages === undefined) {
      if (exists) {
        conn.run(
          `DELETE FROM ${LIST_PACKAGES_TABLE} WHERE project = ? AND path = ?`,
          list.testFile.project,
          list.testFile.path,
        );
      }
      continue;
    }
    if (!exists) {
      conn.db.exec(LIST_PACKAGES_TABLE_SQL);
      exists = true;
    }
    conn.run(
      `INSERT OR REPLACE INTO ${LIST_PACKAGES_TABLE}
         (project, path, packages, list_updated_at, list_updated_by)
       VALUES (?, ?, ?, ?, ?)`,
      list.testFile.project,
      list.testFile.path,
      JSON.stringify(list.packages),
      list.updatedAt,
      list.updatedBy,
    );
  }
}

/** The runner closure a stored row stands for: its list, with its walk's packages while they hold. */
export type StoredClosureOf = (record: TestFileRecord) => RunnerClosure;

/**
 * The store's stored closures as a start keys them. A row whose packages
 * are not recorded with this very write (another write since, an earlier
 * release's, no table, a store `openStore` did not open) gives the list alone.
 */
export function storedClosures(store: Store): StoredClosureOf {
  const bare = (record: TestFileRecord): RunnerClosure => ({
    testFile: record.testFile,
    paths: record.closure.paths,
  });
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return bare;
  }
  if (!hasListPackagesTable(conn)) return bare;
  return (record) => {
    const { testFile } = record;
    const row = conn.get(
      `SELECT p.packages FROM ${LIST_PACKAGES_TABLE} p
       JOIN test_files f ON f.project = p.project AND f.path = p.path
       WHERE p.project = ? AND p.path = ?
         AND p.list_updated_at = ? AND p.list_updated_by IS ?
         AND f.updated_at = p.list_updated_at AND f.updated_by IS p.list_updated_by
         AND f.closure_paths = ?`,
      testFile.project,
      testFile.path,
      record.updatedAt,
      record.updatedBy,
      JSON.stringify(record.closure.paths),
    );
    const packages = row === null ? undefined : parsePackages(row.packages);
    return packages === undefined ? bare(record) : { ...bare(record), packages };
  };
}

/** `RunnerPackages` from stored JSON; `undefined` for anything else. */
function parsePackages(text: unknown): RunnerPackages | undefined {
  if (typeof text !== "string") return undefined;
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (typeof value !== "object" || value === null) return undefined;
  const v = value as Record<string, unknown>;
  if (!isImports(v.imports) || !isStrings(v.builtins)) return undefined;
  if (v.runner !== undefined && !isImports(v.runner)) return undefined;
  return value as RunnerPackages;
}

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((s) => typeof s === "string");
}

function isImports(value: unknown): value is PackageImport[] {
  return (
    Array.isArray(value) &&
    value.every((entry: unknown) => {
      if (typeof entry !== "object" || entry === null) return false;
      const e = entry as Record<string, unknown>;
      return (
        typeof e.from === "string" &&
        typeof e.name === "string" &&
        (e.manifest === undefined || typeof e.manifest === "boolean")
      );
    })
  );
}
