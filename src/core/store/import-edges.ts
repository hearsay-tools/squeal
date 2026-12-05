import { createHash } from "node:crypto";
import { deflateRawSync } from "node:zlib";
import type { EpochMs, ProjectName, RelativePath, WorktreeId } from "../types/common.js";
import type { CheckKey, EnvironmentHash, TestFileRef } from "../types/keys.js";
import type { FileImports, RunnerClosure, RunnerEnvironment } from "../types/runner.js";
import type { Store } from "../types/store.js";
import type { Connection } from "./connection.js";
import {
  hasListWalksTable,
  LIST_WALKS_TABLE,
  type ListWalk,
  walkHash,
  writeListWalks,
} from "./list-walks.js";
import { connectionOf } from "./store.js";

/*
 * Spec 015 D11, "New stored data", under one rule (review 0.1.415-r2, R2):
 * stored import edges belong to a test file's result key. They are written
 * with the closure the daemon keyed, and read only while that key is the
 * worktree's current key for the file, the rule `closureTrust` reads
 * closures by. Nothing else (a path, a blob, a project, an environment)
 * selects a variant, and no edge is checked on its own: the key covers the
 * closure's paths and bytes and the environment, so an edge is exactly as
 * valid as the result. Additive main-store tables, made by the first write,
 * with no `user_version` raise; no key reads them, so they live outside
 * `schema.ts`, which the key-format alarm bundles.
 *
 * - `test_file_imports`: by test file and key, the closure walk's direct
 *   imports, a deflated JSON list of `[path, static, dynamic]`, and the
 *   environment hash the key was keyed with.
 * - `environment_walks`: by project and environment hash, the config, setup
 *   and global setup walks' imports, the environment's files and the roots
 *   its setup chains start at. Read only through a key row that names the
 *   hash, so a setup chain is as valid as the result too.
 * - `test_file_closure_paths` (row 025-42): by worktree, test file and key,
 *   the static closure path list (`paths`, deflated JSON) written only when
 *   a walking runner (`vitest`) serves a cached closure without `imports`
 *   while shut. Read only by `StoredWalks.readers` (named selection), never
 *   as a proven walk (`provenWalks`, `storedAffected`, `reach`, `importers`).
 *   Kept outside `IMPORT_GRAPH_TABLES` so `hasImportGraphTables` stays
 *   unchanged for stores opened by earlier releases.
 * - `test_file_list_walks` (row 011-489, `list-walks.ts`): by test file, the
 *   key of the walk that wrote the shared `test_files` list and the list's
 *   hash, written with the walk; that walk is kept while the row names it.
 *   Outside `IMPORT_GRAPH_TABLES` for the same reason.
 *
 * Names apart from 0.1.415's `import_edges`, `import_targets`,
 * `environment_files`, `environment_inputs` and `worktree_environments`.
 */
export const IMPORT_GRAPH_TABLES: Readonly<Record<string, string>> = {
  test_file_imports: `
CREATE TABLE test_file_imports (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  environment TEXT NOT NULL,
  imports BLOB NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (project, path, key)
) STRICT, WITHOUT ROWID;
`,
  environment_walks: `
CREATE TABLE environment_walks (
  project TEXT NOT NULL,
  environment TEXT NOT NULL,
  files TEXT NOT NULL,
  roots TEXT NOT NULL,
  imports BLOB NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (project, environment)
) STRICT, WITHOUT ROWID;
`,
};

/** Additive table for cache-served shut-runner closure paths (row 025-42). */
export const CLOSURE_PATHS_TABLE = "test_file_closure_paths";

const CLOSURE_PATHS_TABLE_SQL = `
CREATE TABLE IF NOT EXISTS ${CLOSURE_PATHS_TABLE} (
  worktree_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  paths BLOB NOT NULL,
  recorded_at INTEGER NOT NULL,
  PRIMARY KEY (worktree_id, project, path, key)
) STRICT, WITHOUT ROWID;
`;

/** Whether `conn`'s database holds every `IMPORT_GRAPH_TABLES` table. */
export function hasImportGraphTables(conn: Connection): boolean {
  const found = conn.all(
    "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN (SELECT value FROM json_each(?))",
    JSON.stringify(Object.keys(IMPORT_GRAPH_TABLES)),
  );
  return found.length === Object.keys(IMPORT_GRAPH_TABLES).length;
}

/** Whether `conn`'s database holds `test_file_closure_paths` (row 025-42). */
export function hasClosurePathsTable(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      CLOSURE_PATHS_TABLE,
    ) !== null
  );
}

/** Makes each absent `IMPORT_GRAPH_TABLES` table; called inside the writer's transaction. */
function ensureTables(conn: Connection): void {
  if (hasImportGraphTables(conn)) return;
  for (const [name, sql] of Object.entries(IMPORT_GRAPH_TABLES)) {
    if (conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", name) === null) {
      conn.db.exec(sql);
    }
  }
}

/** One walk's direct imports as JSON of `[path, static, dynamic]`, by path. */
function serializeImports(imports: readonly FileImports[]): string {
  const entries = new Map(imports.map((f) => [f.path, [f.path, f.static, f.dynamic] as const]));
  return JSON.stringify([...entries.values()]);
}

/** One walk's direct imports as stored: deflated JSON of `[path, static, dynamic]`, by path. */
export function encodeImports(imports: readonly FileImports[]): Uint8Array {
  return deflateRawSync(serializeImports(imports));
}

/**
 * Row 025-44 (waste row 1): per-connection memo of the last serialized walk
 * stored for each test file (`project\0path`), holding its serialized SHA-256
 * (`walkHash`), the SHA-256 of the compressed bytes inserted (`bytesHash`),
 * and the `key` where those bytes were written (never the JSON or compressed
 * bytes).
 *
 * Memory: entry count is capped at `MAX_WALK_MEMO_ENTRIES` per live
 * `Connection` (freed via `WeakMap` when the connection is collected), with
 * each entry holding the test-file path string, two 44-char base64 SHA-256
 * digests and the `CheckKey` string.
 *
 * Invalidated by:
 * - a changed serialized walk (`walkHash` differs),
 * - the referenced `(project, path, key)` row missing or holding bytes whose
 *   SHA-256 differs from `bytesHash` (including after a rolled-back
 *   transaction or external delete-and-recreate; falls back to
 *   `deflateRawSync`),
 * - a different `Connection`, or
 * - LRU eviction once the connection's map exceeds `MAX_WALK_MEMO_ENTRIES`.
 *
 * Stale entries after an enclosing transaction rollback are harmless because
 * every hit reads the row's blob and verifies `bytesHash` before reusing it;
 * `writeImportGraph` normally runs inside `conn.transaction(...)`, so gating
 * memo writes on `!conn.db.isTransaction` would disable the memo there.
 */
interface LastWalk {
  readonly walkHash: string;
  readonly bytesHash: string;
  readonly key: CheckKey;
}

/** Per-connection cap on remembered test-file walks (covers multi-thousand-file suites). */
export const MAX_WALK_MEMO_ENTRIES = 8_192;

const lastWalkByConnection = new WeakMap<Connection, Map<string, LastWalk>>();

function walkMemoFor(conn: Connection): Map<string, LastWalk> {
  let memo = lastWalkByConnection.get(conn);
  if (memo === undefined) {
    memo = new Map();
    lastWalkByConnection.set(conn, memo);
  }
  return memo;
}

function rememberWalk(memo: Map<string, LastWalk>, fileId: string, entry: LastWalk): void {
  memo.delete(fileId);
  memo.set(fileId, entry);
  if (memo.size > MAX_WALK_MEMO_ENTRIES) {
    const oldest = memo.keys().next().value;
    if (oldest !== undefined) memo.delete(oldest);
  }
}

function hashData(data: string | Uint8Array): string {
  return createHash("sha256").update(data).digest("base64");
}

/** One cache-served closure's path list as stored: deflated JSON of unique relative paths. */
export function encodePaths(paths: readonly RelativePath[]): Uint8Array {
  return deflateRawSync(JSON.stringify([...new Set(paths)]));
}

/** What a runner part fetched beside the closures it set: its runner closures and environments. */
export interface FetchedPart {
  readonly closures?: readonly RunnerClosure[];
  readonly environments?: readonly RunnerEnvironment[] | null;
}

/** What `recordImportGraph` reads of a scheduler's context, after the part's keys are set. */
export interface ImportGraphSource {
  readonly store: Store;
  readonly worktreeId?: WorktreeId;
  readonly now: () => EpochMs;
  readonly keys: {
    readonly index: {
      environment(project: ProjectName): EnvironmentHash | undefined;
      key(testFile: TestFileRef): CheckKey | null;
    };
    environmentFiles(project: ProjectName): readonly RelativePath[];
    runnerOf?(project: ProjectName): string | undefined;
  };
}

/**
 * Spec 015 D11's stored data of `fetched`, by the keys the part just set:
 * each closure's walk under its test file's key, each environment's walks
 * under its hash, and (row 025-42) each walking runner's cache-served
 * walkless closure path list under its worktree and key. In a transaction
 * of its own, or a savepoint of the caller's. A store not opened by
 * `openStore` (a test's fake) stores none.
 */
export function recordImportGraph(
  source: ImportGraphSource,
  fetched: FetchedPart,
  written: ReadonlyMap<string, WrittenList> = new Map(),
): void {
  const { keys } = source;
  const walks: KeyedWalk[] = [];
  const lists: ListWalk[] = [];
  const walkless = new Map(written);
  const closurePaths: KeyedClosurePaths[] = [];
  for (const closure of fetched.closures ?? []) {
    const key = keys.index.key(closure.testFile);
    const environment = keys.index.environment(closure.testFile.project);
    if (key === null || environment === undefined) continue;
    if (closure.imports !== undefined) {
      walks.push({ testFile: closure.testFile, key, environment, imports: closure.imports });
      const id = `${closure.testFile.project}\0${closure.testFile.path}`;
      const list = written.get(id);
      if (list !== undefined) {
        walkless.delete(id);
        const hash = walkHash(serializeImports(closure.imports));
        lists.push({ ...list, testFile: closure.testFile, key, walkHash: hash });
      }
    } else if (
      source.worktreeId !== undefined &&
      keys.runnerOf?.(closure.testFile.project) === "vitest"
    ) {
      closurePaths.push({
        worktreeId: source.worktreeId,
        testFile: closure.testFile,
        key,
        paths: closure.paths,
      });
    }
  }
  const environments = (fetched.environments ?? []).flatMap(({ project, roots, imports }) => {
    const hash = keys.index.environment(project);
    const files = keys.environmentFiles(project);
    return hash === undefined
      ? []
      : [{ project, hash, files, roots: roots ?? [], imports: imports ?? [] }];
  });
  const unwalked = [...walkless.values()].map((list) => list.testFile);
  if (
    walks.length === 0 &&
    environments.length === 0 &&
    closurePaths.length === 0 &&
    unwalked.length === 0
  ) {
    return;
  }
  let conn: Connection;
  try {
    conn = connectionOf(source.store);
  } catch {
    return;
  }
  const write: ImportGraphWrite = {
    now: source.now(),
    walks,
    environments,
    ...(closurePaths.length > 0 ? { closurePaths } : {}),
    ...(lists.length > 0 ? { lists } : {}),
    ...(unwalked.length > 0 ? { walkless: unwalked } : {}),
  };
  conn.transaction(() => writeImportGraph(conn, write));
}

/** Row 011-489: a shared list `storeClosures` just wrote, as `test_files` holds it. */
export interface WrittenList {
  readonly testFile: TestFileRef;
  readonly paths: readonly RelativePath[];
  readonly updatedAt: EpochMs;
  readonly updatedBy: string;
}

/** A closure's walk, under the key its test file was keyed with. */
export interface KeyedWalk {
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly environment: EnvironmentHash;
  readonly imports: readonly FileImports[];
}

/** A cache-served shut-runner closure's path list, under its worktree and key (row 025-42). */
export interface KeyedClosurePaths {
  readonly worktreeId: WorktreeId;
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly paths: readonly RelativePath[];
}

/** One daemon's writes of a runner part. */
export interface ImportGraphWrite {
  readonly now: EpochMs;
  readonly walks: readonly KeyedWalk[];
  /** Each project's environment, its walks, files and roots, under the hash just read. */
  readonly environments: readonly {
    readonly project: ProjectName;
    readonly hash: EnvironmentHash;
    readonly files: readonly RelativePath[];
    readonly roots: readonly RelativePath[];
    readonly imports: readonly FileImports[];
  }[];
  /** Row 025-42: cache-served walkless closure path lists for a walking runner while shut. */
  readonly closurePaths?: readonly KeyedClosurePaths[];
  /** Row 011-489: the shared lists written with these walks (`list-walks.ts`). */
  readonly lists?: readonly ListWalk[];
  /** Row 011-489 (review wave-151 B1): shared lists written with no walk; their records go. */
  readonly walkless?: readonly TestFileRef[];
}

function insertWalk(
  conn: Connection,
  memo: Map<string, LastWalk>,
  walk: KeyedWalk,
  now: EpochMs,
): void {
  const { project, path } = walk.testFile;
  const fileId = `${project}\0${path}`;
  const serialized = serializeImports(walk.imports);
  const walkHash = hashData(serialized);
  const prev = memo.get(fileId);
  let bytes: Uint8Array | null = null;
  let bytesHash = "";
  if (prev !== undefined && prev.walkHash === walkHash && prev.key !== walk.key) {
    const source = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      project,
      path,
      prev.key,
    );
    if (
      source !== null &&
      source.imports instanceof Uint8Array &&
      hashData(source.imports) === prev.bytesHash
    ) {
      bytes = source.imports;
      bytesHash = prev.bytesHash;
    } else {
      memo.delete(fileId);
    }
  }
  if (bytes === null) {
    bytes = deflateRawSync(serialized);
    bytesHash = hashData(bytes);
  }
  const inserted = conn.run(
    `INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)
     VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (project, path, key) DO NOTHING`,
    project,
    path,
    walk.key,
    walk.environment,
    bytes,
    now,
  );
  if (inserted > 0) rememberWalk(memo, fileId, { walkHash, bytesHash, key: walk.key });
}

/**
 * The prune after one walk of a test file: its walks at keys no worktree
 * holds go. Always run, even when this worktree's key did not change (025-44,
 * row 12): another worktree's moved key or a removed worktree can leave
 * orphaned rows here. Row 011-489: the walk that wrote the shared list stays
 * while the list names it (`list-walks.ts`); `listed` when this write made
 * the table, which is otherwise looked up once.
 */
function walkPruner(conn: Connection, listed: boolean): (walk: KeyedWalk) => void {
  let keep: string | undefined;
  return ({ testFile: { project, path }, key }) => {
    keep ??=
      listed || hasListWalksTable(conn)
        ? ` AND key NOT IN (SELECT key FROM ${LIST_WALKS_TABLE} WHERE project = ? AND path = ?)`
        : "";
    conn.run(
      `DELETE FROM test_file_imports WHERE project = ? AND path = ? AND key <> ? AND key NOT IN (
         SELECT key FROM test_file_keys
         WHERE project = ? AND path = ? AND key IS NOT NULL
           AND worktree_id IN (SELECT id FROM worktrees))${keep}`,
      project,
      path,
      key,
      project,
      path,
      ...(keep === "" ? [] : [project, path]),
    );
  };
}

/**
 * Stores `write`; the caller holds the transaction. One key's walk is one
 * walk, so a row stays as first written; a test file's rows at keys no
 * worktree holds now go, and so do the environment walks no row names
 * and no project reads now. Row 025-42: a real walk replaces any closure-path
 * row at its key and prunes rows of removed worktrees or unheld keys; a
 * cache-served path list never inserts beside a real walk at the same key.
 */
export function writeImportGraph(conn: Connection, write: ImportGraphWrite): void {
  const hasWalkOrEnv = write.walks.length > 0 || write.environments.length > 0;
  if (hasWalkOrEnv) ensureTables(conn);
  for (const env of write.environments) {
    if (
      conn.get(
        "SELECT 1 AS found FROM environment_walks WHERE project = ? AND environment = ?",
        env.project,
        env.hash,
      ) === null
    ) {
      conn.run(
        `INSERT INTO environment_walks (project, environment, files, roots, imports, recorded_at)
         VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (project, environment) DO NOTHING`,
        env.project,
        env.hash,
        JSON.stringify(env.files),
        JSON.stringify(env.roots),
        encodeImports(env.imports),
        write.now,
      );
    }
  }
  let pathsTable: boolean | undefined;
  const hasPathsTable = () => {
    pathsTable ??= hasClosurePathsTable(conn);
    return pathsTable;
  };
  writeListWalks(conn, write.lists ?? [], write.walkless ?? [], write.now);
  const prune = walkPruner(conn, (write.lists?.length ?? 0) > 0);
  const memo = walkMemoFor(conn);
  for (const walk of write.walks) {
    const { project, path } = walk.testFile;
    if (
      conn.get(
        "SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        project,
        path,
        walk.key,
      ) === null
    ) {
      insertWalk(conn, memo, walk, write.now);
    }
    prune(walk);
    if (hasPathsTable()) pruneClosurePathsAfterWalk(conn, walk.testFile, walk.key);
  }
  const read = new Set(write.environments.map((env) => `${env.project}\0${env.hash}`));
  const projects = new Set([
    ...write.walks.map((w) => w.testFile.project),
    ...write.environments.map((e) => e.project),
  ]);
  for (const project of projects) {
    for (const row of conn.all(
      `SELECT environment FROM environment_walks WHERE project = ? AND environment NOT IN (
         SELECT environment FROM test_file_imports WHERE project = ?)`,
      project,
      project,
    )) {
      const environment = String(row.environment);
      if (read.has(`${project}\0${environment}`)) continue;
      conn.run(
        "DELETE FROM environment_walks WHERE project = ? AND environment = ?",
        project,
        environment,
      );
    }
  }
  const closurePaths = write.closurePaths ?? [];
  if (closurePaths.length > 0) {
    writeClosurePaths(
      conn,
      closurePaths,
      write.now,
      hasWalkOrEnv || hasImportGraphTables(conn),
      hasPathsTable(),
    );
  }
}

/** Drops any closure-path row replaced by `key`, unheld by its worktree, or of a removed worktree. */
function pruneClosurePathsAfterWalk(conn: Connection, testFile: TestFileRef, key: CheckKey): void {
  conn.run(
    `DELETE FROM ${CLOSURE_PATHS_TABLE}
     WHERE (
       project = ? AND path = ?
       AND (
         key = ?
         OR NOT EXISTS (
           SELECT 1 FROM test_file_keys k
           WHERE k.worktree_id = ${CLOSURE_PATHS_TABLE}.worktree_id
             AND k.project = ${CLOSURE_PATHS_TABLE}.project
             AND k.path = ${CLOSURE_PATHS_TABLE}.path
             AND k.key = ${CLOSURE_PATHS_TABLE}.key
         )
       )
     ) OR worktree_id NOT IN (SELECT id FROM worktrees)`,
    testFile.project,
    testFile.path,
    key,
  );
}

/** Stores cache-served closure path lists; skips any key that already holds a real walk. */
function writeClosurePaths(
  conn: Connection,
  entries: readonly KeyedClosurePaths[],
  now: EpochMs,
  hasWalksTable: boolean,
  tableExists: boolean,
): void {
  let ensured = tableExists;
  for (const entry of entries) {
    const { project, path } = entry.testFile;
    if (
      hasWalksTable &&
      conn.get(
        "SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        project,
        path,
        entry.key,
      ) !== null
    ) {
      if (ensured) pruneClosurePathsAfterWalk(conn, entry.testFile, entry.key);
      continue;
    }
    if (!ensured) {
      conn.db.exec(CLOSURE_PATHS_TABLE_SQL);
      ensured = true;
    }
    if (
      conn.get(
        `SELECT 1 AS found FROM ${CLOSURE_PATHS_TABLE}
         WHERE worktree_id = ? AND project = ? AND path = ? AND key = ?`,
        entry.worktreeId,
        project,
        path,
        entry.key,
      ) === null
    ) {
      const encoded = encodePaths(entry.paths);
      if (hasWalksTable) {
        conn.run(
          `INSERT INTO ${CLOSURE_PATHS_TABLE} (worktree_id, project, path, key, paths, recorded_at)
           SELECT ?, ?, ?, ?, ?, ?
           WHERE NOT EXISTS (
             SELECT 1 FROM test_file_imports WHERE project = ? AND path = ? AND key = ?
           )
           ON CONFLICT (worktree_id, project, path, key) DO NOTHING`,
          entry.worktreeId,
          project,
          path,
          entry.key,
          encoded,
          now,
          project,
          path,
          entry.key,
        );
      } else {
        conn.run(
          `INSERT INTO ${CLOSURE_PATHS_TABLE} (worktree_id, project, path, key, paths, recorded_at)
           VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (worktree_id, project, path, key) DO NOTHING`,
          entry.worktreeId,
          project,
          path,
          entry.key,
          encoded,
          now,
        );
      }
    }
    conn.run(
      `DELETE FROM ${CLOSURE_PATHS_TABLE}
       WHERE (worktree_id = ? AND project = ? AND path = ? AND key <> ?)
          OR worktree_id NOT IN (SELECT id FROM worktrees)`,
      entry.worktreeId,
      project,
      path,
      entry.key,
    );
  }
}
