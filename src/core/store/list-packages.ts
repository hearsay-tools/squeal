import type { RelativePath } from "../types/common.js";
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
 * Review 025-w17 B1 and S1 (repair R2): the packages a walk finds are a
 * function of what it read: the listed files' bytes, the project's
 * environment and its install. A list's paths existing here prove none of
 * that: another worktree's walk of other bytes can return the same list with
 * other imports, and two import sets can resolve to one dependency closure
 * until an install moves a package only one of them names. So each list's
 * packages are stored with the own-walk view of the list at write time
 * (`walkViews`, `walk-view.ts`: the environment, the whole installed
 * fingerprint, each listed path's hash or absence), and a start attaches
 * them only where the view of the current stored list here equals it. No
 * view here, no record, a malformed one or another view: the list keys
 * without packages, by the whole fingerprint, as before. The view names the
 * list's paths, so a record never certifies another list, and which write
 * put the `test_files` row there no longer matters (the writer and time of
 * the candidate's table, S1, are gone).
 *
 * The packages themselves are stored, not the segment they key to: the key
 * resolves them through this worktree's install at each keying, so a
 * lockfile or install change still moves it.
 *
 * Additive, as `test_file_list_walks` (`list-walks.ts`): made by the first
 * write, no `user_version` raise and no column on `test_files` (011 C7). A
 * store without it (an earlier release's) gives no packages. The table is
 * named anew: one the unreleased candidate made (`test_file_list_packages`,
 * no view) is never read.
 */

/** The table of the packages each shared list was walked with, and the view they were walked at. */
export const LIST_PACKAGES_TABLE = "test_file_list_package_views";

const LIST_PACKAGES_TABLE_SQL = `
CREATE TABLE ${LIST_PACKAGES_TABLE} (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  packages TEXT NOT NULL,
  view TEXT NOT NULL,
  PRIMARY KEY (project, path)
) STRICT, WITHOUT ROWID;
`;

/** A walked list as `storeClosures` writes it: its walk's packages and the view of the list then. */
export interface ListPackages {
  readonly testFile: TestFileRef;
  /** Absent: the walk found none, or no view proves them; any earlier record of the list goes. */
  readonly packages: RunnerPackages | undefined;
  readonly view: string | undefined;
}

/** The view of `list` for `ref` here (`WalkView`, `walk-view.ts`); `undefined` where none is. */
export type ListView = (ref: TestFileRef, list: readonly RelativePath[]) => string | undefined;

function hasListPackagesTable(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      LIST_PACKAGES_TABLE,
    ) !== null
  );
}

/**
 * Records each of `lists`' packages with its view, in the transaction that
 * writes the list, and drops the record of each written without both; the
 * caller holds the transaction, so a rolled-back write records nothing and
 * takes a table made here away again.
 */
export function writeListPackages(conn: Connection, lists: readonly ListPackages[]): void {
  let exists = hasListPackagesTable(conn);
  for (const list of lists) {
    if (list.packages === undefined || list.view === undefined) {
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
      `INSERT OR REPLACE INTO ${LIST_PACKAGES_TABLE} (project, path, packages, view)
       VALUES (?, ?, ?, ?)`,
      list.testFile.project,
      list.testFile.path,
      JSON.stringify(list.packages),
      list.view,
    );
  }
}

/**
 * Row 025-65, repair 2: drops the package records of `refs`, lists a start
 * deleted because they name a touched path (`TestFileRepo.forgetNaming`);
 * the caller holds the transaction.
 */
export function forgetListPackages(conn: Connection, refs: readonly TestFileRef[]): void {
  if (!hasListPackagesTable(conn)) return;
  for (const ref of refs) {
    conn.run(
      `DELETE FROM ${LIST_PACKAGES_TABLE} WHERE project = ? AND path = ?`,
      ref.project,
      ref.path,
    );
  }
}

/** The runner closure a stored row stands for: its list, with its walk's packages where proven. */
export type StoredClosureOf = (record: TestFileRecord) => RunnerClosure;

/**
 * The store's stored closures as a start keys them. A row's packages are
 * attached only when `views` gives its list here the view they were walked
 * at; otherwise (no view here, no record, an earlier release's store, a
 * store `openStore` did not open) the list alone.
 */
export function storedClosures(store: Store, views: ListView): StoredClosureOf {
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
      `SELECT packages, view FROM ${LIST_PACKAGES_TABLE} WHERE project = ? AND path = ?`,
      testFile.project,
      testFile.path,
    );
    if (row === null) return bare(record);
    const view = views(testFile, record.closure.paths);
    if (view === undefined || view !== row.view) return bare(record);
    const packages = parsePackages(row.packages);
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
