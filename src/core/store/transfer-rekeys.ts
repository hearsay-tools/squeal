import { testFileId } from "../keys/reverse-index.js";
import type { ProjectName, RelativePath, WorktreeId } from "../types/common.js";
import type { CheckKey, EnvironmentHash } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { Connection, Row } from "./connection.js";
import { connectionOf } from "./store.js";
import {
  type ExportedTestFile,
  listHash,
  observedHash,
  staticListHash,
} from "./transfer-bundle.js";
import type { RekeyOutcome } from "./transfer-rekey.js";

/*
 * Spec 018 D11 as amended 2026-12-05 (row 018-79): each worktree's re-key of
 * an import is its own. `import_rekeys` holds, by worktree, import and test
 * file, the key that worktree re-keyed the file to, or why it did not, with
 * the hash of the list it compared (its own: `Rekeying.closure`), so a
 * later change of that list is seen as one. The import's rows
 * (`import_files`) keep the meaning earlier releases read, the key the
 * importing worktree stored at, and the export's own rows are apart
 * (`import_exported_files`, repair R1); results are shared by key.
 * Additive, made by the first re-key, outside `schema.ts` like
 * `IMPORT_TABLES`, and apart from them, so a store whose imports an earlier
 * release made still reads them before its first re-key.
 */

export const REKEY_TABLE = `
CREATE TABLE import_rekeys (
  worktree_id TEXT NOT NULL,
  import_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  list TEXT NOT NULL,
  key TEXT,
  environment TEXT,
  closure TEXT,
  observed TEXT,
  refused TEXT,
  PRIMARY KEY (worktree_id, import_id, project, path)
) STRICT, WITHOUT ROWID;
`;

/** Why a worktree's re-key kept a file at the exported key (D11). */
export type RekeyRefusal =
  /** This repository does not hold the export's commit. */
  | "commit"
  /** The exported key does not come out of the export's own list and parts. */
  | "unproven"
  /** D10 finds the environments different, or this worktree records none yet. */
  | "environment"
  /** This worktree keys the file by no list yet. */
  | "unlisted"
  /** This worktree's list lacks a path the exported run read (review wave-5 B1). */
  | "list";

const REFUSALS: readonly RekeyRefusal[] = ["commit", "unproven", "environment", "unlisted", "list"];

/** One worktree's re-key of one exported file, as stored. */
export interface ImportRekeyRecord {
  readonly worktreeId: WorktreeId;
  readonly importId: string;
  readonly project: ProjectName;
  readonly path: RelativePath;
  /** `listHash` of the list the re-key compared; `""` without one. */
  readonly list: string;
  /** The key the file's results went at here; `null` when refused. */
  readonly key: CheckKey | null;
  readonly environment: EnvironmentHash | null;
  /** `staticListHash` and `observedHash` of the key's inputs, as `import_files` holds them. */
  readonly closure: string | null;
  readonly observed: string | null;
  readonly refused: RekeyRefusal | null;
}

/** The hash of `list` a row compares, `""` without one. */
export function rekeyListHash(list: readonly RelativePath[] | undefined | null): string {
  return list === undefined || list === null ? "" : listHash(list);
}

function hasTable(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      "import_rekeys",
    ) !== null
  );
}

/** `store`'s connection when the table exists, else `null` (a fake store too). */
function readable(store: Store): Connection | null {
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return null;
  }
  return hasTable(conn) ? conn : null;
}

/**
 * How many imports a worktree keeps its re-keys of: the one it records and
 * the newest others, since each worktree's rows repeat an import's files;
 * an older import's file reads as the export holds it (D5). The store's
 * prune drops an expired import nothing uses with its rows here, and a
 * worktree's rows once it is no longer registered and their import is
 * recorded and expired (row 018-85, `prune-imports.ts`).
 */
export const REKEYED_IMPORTS = 4;

/**
 * Records `worktreeId`'s re-key of each of `files` (`outcomes` by
 * `testFileId`), and drops its rows of imports beyond the newest
 * `REKEYED_IMPORTS`; inside the import's slice, after `ensureImportTables`.
 */
export function recordRekeys(
  store: Store,
  worktreeId: WorktreeId,
  importId: string,
  files: readonly ExportedTestFile[],
  outcomes: ReadonlyMap<string, RekeyOutcome>,
): void {
  const conn = connectionOf(store);
  if (!hasTable(conn)) conn.db.exec(REKEY_TABLE);
  for (const f of files) {
    const outcome = outcomes.get(testFileId(f));
    if (outcome === undefined) continue;
    const done = "key" in outcome;
    conn.run(
      `INSERT OR REPLACE INTO import_rekeys
         (worktree_id, import_id, project, path, list, key, environment, closure, observed, refused)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      worktreeId,
      importId,
      f.project,
      f.path,
      rekeyListHash(done ? outcome.closure : outcome.list),
      done ? outcome.key : null,
      done ? outcome.environment : null,
      done ? staticListHash(outcome.closure, outcome.observed.observed) : null,
      done ? observedHash(outcome.observed) : null,
      done ? null : outcome.refused,
    );
  }
  // Row 018-79 R3: an import's further identities are not imports of their own here.
  conn.run(
    `DELETE FROM import_rekeys WHERE worktree_id = ? AND import_id <> ?
       AND import_id NOT IN (
         SELECT id FROM imports WHERE id NOT IN (SELECT id FROM import_identities)
         ORDER BY imported_at DESC, id LIMIT ?)`,
    worktreeId,
    importId,
    REKEYED_IMPORTS - 1,
  );
}

/** `worktreeId`'s re-keys, of `importId` when given, by import, project and path. */
export function importRekeys(
  store: Store,
  worktreeId: WorktreeId,
  importId?: string,
): ImportRekeyRecord[] {
  const conn = readable(store);
  if (conn === null) return [];
  const rows =
    importId === undefined
      ? conn.all(
          "SELECT * FROM import_rekeys WHERE worktree_id = ? ORDER BY import_id, project, path",
          worktreeId,
        )
      : conn.all(
          "SELECT * FROM import_rekeys WHERE worktree_id = ? AND import_id = ? ORDER BY project, path",
          worktreeId,
          importId,
        );
  return rows.map(toRecord);
}

/** The ids of the imports `worktreeId` re-keyed, among `importIds`. */
export function rekeyedHere(
  store: Store,
  worktreeId: WorktreeId,
  importIds: readonly string[],
): string[] {
  const conn = readable(store);
  if (conn === null || importIds.length === 0) return [];
  return conn
    .all(
      `SELECT DISTINCT import_id FROM import_rekeys
       WHERE worktree_id = ? AND import_id IN (SELECT value FROM json_each(?)) ORDER BY import_id`,
      worktreeId,
      JSON.stringify(importIds),
    )
    .map((row) => String(row.import_id));
}

const text = (value: unknown): string | null => (value === null ? null : String(value));

function toRecord(row: Row): ImportRekeyRecord {
  const refused = text(row.refused);
  return {
    worktreeId: String(row.worktree_id),
    importId: String(row.import_id),
    project: String(row.project),
    path: String(row.path),
    list: String(row.list),
    key: text(row.key),
    environment: text(row.environment),
    closure: text(row.closure),
    observed: text(row.observed),
    // A reason a later release adds reads as a refusal of the list.
    refused: refused === null ? null : (REFUSALS.find((r) => r === refused) ?? ("list" as const)),
  };
}
