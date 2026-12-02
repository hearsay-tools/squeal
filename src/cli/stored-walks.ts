import { inflateRawSync } from "node:zlib";
import { testFileId } from "../core/keys/reverse-index.js";
import type { Connection } from "../core/store/connection.js";
import {
  CLOSURE_PATHS_TABLE,
  hasClosurePathsTable,
  hasImportGraphTables,
} from "../core/store/import-edges.js";
import { connectionOf } from "../core/store/store.js";
import type { RelativePath } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";

/*
 * Row 011-403 (gh-242, `tasks/011-402/notes.md`): a named selection the
 * daemon did not answer reads the stored import graph beside the stored
 * closures. A walk is stored under the key it was walked at (015 D11), so
 * the walk at this worktree's current key of a test file is this worktree's
 * whoever wrote it, where the one closure record per test file holds only
 * for its writer's key (001 D6's rule, 011-234 finding 1). Each walk is read
 * at the key of the row the selection read (as `readImportGraph` reads one,
 * but at that row's key), so a key that moves between the two reads never
 * pairs a row with another key's walk.
 *
 * Row 025-42: when a walking runner (`vitest`) serves a cached closure
 * without `imports` while shut, no walk is written to `test_file_imports`;
 * instead, the static path list is stored in `test_file_closure_paths` under
 * `(worktree_id, project, path, key)`. Only `readers()` falls back to it
 * when `test_file_imports` has no row at `row.key`, adding no SQL when every
 * row has a walk. `importers()` stays on `test_file_imports` alone.
 */

/** One stored walk entry (`encodeImports`): a visited path, its static and dynamic imports. */
type WalkEntry = [RelativePath, RelativePath[], RelativePath[]];

/** What one stored walk holds: every path it visits, and what the test file's own entry imports. */
interface ReadWalk {
  readonly visited: ReadonlySet<RelativePath>;
  readonly imports: ReadonlySet<RelativePath>;
}

/** The paths each stored walk visits, by test file and key: a key's walk never changes. */
export class StoredWalks {
  readonly #walks = new Map<string, ReadWalk>();
  readonly #closurePaths = new Map<string, ReadonlySet<RelativePath>>();

  /**
   * The rows whose walk at their current key visits `rel`: imports it, or
   * is it; or (row 025-42) when no walk exists at that key, whose worktree
   * and key holds a cache-served path list in `test_file_closure_paths`
   * naming `rel`. A row with neither is not among them.
   */
  readers(
    store: Store,
    rows: readonly TestFileKeyRecord[],
    rel: RelativePath,
  ): TestFileKeyRecord[] {
    const readWalk = this.#reader(store);
    let readPaths: ((row: TestFileKeyRecord) => ReadonlySet<RelativePath> | undefined) | undefined;
    return rows.filter((row) => {
      const walk = readWalk(row);
      if (walk !== undefined) return walk.visited.has(rel);
      readPaths ??= this.#pathsReader(store);
      return readPaths(row)?.has(rel) === true;
    });
  }

  /**
   * Row 011-446: the rows whose own entry in their walk at their current key
   * imports `rel`, statically or dynamically: its direct importers, as the
   * stored graph splits them for the edit cut (row 021-30). A row with no
   * walk at its key is not among them.
   */
  importers(
    store: Store,
    rows: readonly TestFileKeyRecord[],
    rel: RelativePath,
  ): TestFileKeyRecord[] {
    const read = this.#reader(store);
    return rows.filter((row) => read(row)?.imports.has(rel) === true);
  }

  /** Reads a row's walk at its key, once per test file and key, on one connection per call. */
  #reader(store: Store): (row: TestFileKeyRecord) => ReadWalk | undefined {
    let conn: Connection | null | undefined;
    return (row) => {
      if (row.key === null) return undefined;
      const id = `${testFileId(row.testFile)}\0${row.key}`;
      const known = this.#walks.get(id);
      if (known !== undefined) return known;
      conn ??= walkConnection(store);
      const stored = conn?.get(
        "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        row.testFile.project,
        row.testFile.path,
        row.key,
      );
      if (stored === null || stored === undefined) return undefined;
      const visited = new Set<RelativePath>();
      const imports = new Set<RelativePath>();
      for (const [path, statics, dynamics] of decode(stored.imports as Uint8Array)) {
        visited.add(path);
        for (const target of [...statics, ...dynamics]) {
          visited.add(target);
          if (path === row.testFile.path) imports.add(target);
        }
      }
      const walk = { visited, imports };
      this.#walks.set(id, walk);
      return walk;
    };
  }

  /** Reads a row's cache-served closure path list in one statement, lazily if the table exists. */
  #pathsReader(store: Store): (row: TestFileKeyRecord) => ReadonlySet<RelativePath> | undefined {
    let conn: Connection | null | undefined;
    return (row) => {
      if (row.key === null) return undefined;
      const id = `${row.worktreeId}\0${testFileId(row.testFile)}\0${row.key}`;
      const known = this.#closurePaths.get(id);
      if (known !== undefined) return known;
      conn ??= closurePathsConnection(store);
      const stored = conn?.get(
        `SELECT paths FROM ${CLOSURE_PATHS_TABLE}
         WHERE worktree_id = ? AND project = ? AND path = ? AND key = ?`,
        row.worktreeId,
        row.testFile.project,
        row.testFile.path,
        row.key,
      );
      if (stored === null || stored === undefined) return undefined;
      const paths = new Set(decodePaths(stored.paths as Uint8Array));
      this.#closurePaths.set(id, paths);
      return paths;
    };
  }
}

function decode(bytes: Uint8Array): WalkEntry[] {
  return JSON.parse(inflateRawSync(bytes).toString("utf8")) as WalkEntry[];
}

function decodePaths(bytes: Uint8Array): RelativePath[] {
  return JSON.parse(inflateRawSync(bytes).toString("utf8")) as RelativePath[];
}

/** The store's connection when it holds the graph tables; `null` otherwise, or for a test's fake store. */
function walkConnection(store: Store): Connection | null {
  try {
    const conn = connectionOf(store);
    return hasImportGraphTables(conn) ? conn : null;
  } catch {
    return null;
  }
}

/** The store's connection when it holds `test_file_closure_paths`; `null` otherwise, or for a fake store. */
function closurePathsConnection(store: Store): Connection | null {
  try {
    const conn = connectionOf(store);
    return hasClosurePathsTable(conn) ? conn : null;
  } catch {
    return null;
  }
}
