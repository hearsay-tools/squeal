import type { CommitSha, EpochMs, ProjectName, RelativePath } from "../types/common.js";
import type { CheckKey, EnvironmentHash, TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { Connection, Row } from "./connection.js";
import { connectionOf } from "./store.js";
import { hasIdentities, IDENTITY_TABLE, identityImports } from "./transfer-identities.js";

/*
 * Spec 018 D3 step 1 and D5: what each `squeal import` added, so status can
 * name the import a result came from and count its files. Additive
 * main-store tables, made by the first import, with no `user_version` raise;
 * no key reads them, so they live outside `schema.ts`, which the key-format
 * alarm bundles (the pattern of `IMPORT_GRAPH_TABLES`).
 *
 * - `imports`: by import id, the export's header as JSON, the file's hash
 *   and when it was imported.
 * - `import_files`: by import and test file, the key the importing
 *   worktree stored its results at (the exported key, or its re-key, D11),
 *   the environment hash, and one hash each of the closure list and
 *   observed entries that key was computed from (D5's reasons). Every
 *   release since 0.1.431 reads it so. A row, once written, never changes:
 *   a key the import's own row does not hold goes under another identity
 *   of the import, with its own `imports` and `import_files` rows
 *   (`transfer-identities.ts`; row 018-79 repairs R1 and R3, reviews
 *   0.1.754 and 0.1.754-r2 B1).
 *
 * Row 018-79: each worktree's re-key is its own (`import_rekeys`,
 * `transfer-rekeys.ts`), and the export's own key, environment and lists go
 * to `import_exported_files` (`EXPORTED_TABLE`), which no earlier release
 * reads; status reads a file there and lays this worktree's re-key on top.
 */
export const IMPORT_TABLES: Readonly<Record<string, string>> = {
  imports: `
CREATE TABLE imports (
  id TEXT PRIMARY KEY,
  header TEXT NOT NULL,
  file_hash TEXT NOT NULL,
  imported_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
`,
  import_files: `
CREATE TABLE import_files (
  import_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  environment TEXT NOT NULL,
  closure TEXT NOT NULL,
  observed TEXT NOT NULL,
  PRIMARY KEY (import_id, project, path)
) STRICT, WITHOUT ROWID;
`,
};

/**
 * Row 018-79 repair R1: by import and test file, the export's own key,
 * environment hash and list hashes, the columns of `import_files`. Apart
 * from `IMPORT_TABLES`, so a store whose imports an earlier release made
 * reads them before its first import here, and made by it.
 */
export const EXPORTED_TABLE = `
CREATE TABLE import_exported_files (
  import_id TEXT NOT NULL,
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  environment TEXT NOT NULL,
  closure TEXT NOT NULL,
  observed TEXT NOT NULL,
  PRIMARY KEY (import_id, project, path)
) STRICT, WITHOUT ROWID;
`;

/** Where an export came from, as its header records it (018 D2). */
export type ExportSource =
  | {
      readonly kind: "github";
      readonly repository: string | null;
      readonly runId: string | null;
      readonly ref: string | null;
      readonly event: string | null;
      readonly sha: string | null;
    }
  | { readonly kind: "local" };

/** An export's header (018 D2). */
export interface ExportHeader {
  readonly squealVersion: string;
  readonly keyFormat: number;
  readonly commit: CommitSha;
  readonly dirty: boolean;
  readonly createdAt: EpochMs;
  readonly source: ExportSource;
  /**
   * Spec 018 D40: `true` on an export `ci export --carry` wrote, whose passes
   * a selected PR run carried forward; absent on a full run's export. Never
   * full-suite evidence (`ci proof` refuses it, D41).
   */
  readonly carry?: boolean;
  /**
   * 032-719: `true` when no set in the export can have lost a row to a store's
   * clean-up. The Rust daemon counts nothing of an export without it.
   */
  readonly wholeSets?: boolean;
}

/** One import, as stored. */
export interface ImportRecord {
  readonly id: string;
  readonly header: ExportHeader;
  readonly fileHash: string;
  readonly importedAt: EpochMs;
}

/** One exported test file of an import, as stored. */
export interface ImportFileRecord {
  readonly importId: string;
  readonly project: ProjectName;
  readonly path: RelativePath;
  readonly key: CheckKey;
  readonly environment: EnvironmentHash;
  /**
   * The hash of the closure list the key was computed over, less its
   * observed paths (`staticListHash`, 018 D15); `""` when the export held
   * none. A row stored before row 018-18 hashes the whole list (`listHash`).
   */
  readonly closure: string;
  /** The hash of the observed entries the key took (`observedHash`). */
  readonly observed: string;
}

/**
 * Spec 018 D4: `CI run <id> on <repository> at <commit8>`, or `local export
 * at <commit8>`.
 */
export function sourceLabel(header: ExportHeader): string {
  const at = header.commit === null ? "an unborn commit" : header.commit.slice(0, 8);
  if (header.source.kind === "local") return `local export at ${at}`;
  const { runId, repository } = header.source;
  return `CI run ${runId ?? "?"} on ${repository ?? "an unnamed repository"} at ${at}`;
}

/** Whether `conn`'s database holds every `IMPORT_TABLES` table. */
function hasTables(conn: Connection): boolean {
  const found = conn.all(
    "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN (SELECT value FROM json_each(?))",
    JSON.stringify(Object.keys(IMPORT_TABLES)),
  );
  return found.length === Object.keys(IMPORT_TABLES).length;
}

/** Whether `conn`'s database holds `import_exported_files`. */
function hasExported(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      "import_exported_files",
    ) !== null
  );
}

/**
 * Makes each absent `IMPORT_TABLES` table, `EXPORTED_TABLE` and
 * `IDENTITY_TABLE`; inside the importer's transaction.
 */
export function ensureImportTables(conn: Connection): void {
  if (!hasExported(conn)) conn.db.exec(EXPORTED_TABLE);
  if (!hasIdentities(conn)) conn.db.exec(IDENTITY_TABLE);
  if (hasTables(conn)) return;
  for (const [name, sql] of Object.entries(IMPORT_TABLES)) {
    if (conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", name) === null) {
      conn.db.exec(sql);
    }
  }
}

/** `store`'s connection with the tables made, or `null` for a store without them or a test's fake. */
function readable(store: Store): Connection | null {
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return null;
  }
  return hasTables(conn) ? conn : null;
}

/** Every import, newest first; empty before the first. A header this release cannot read is left out. */
export function listImports(store: Store): ImportRecord[] {
  const conn = readable(store);
  if (conn === null) return [];
  return conn.all("SELECT * FROM imports ORDER BY imported_at DESC, id").flatMap((row) => {
    const header = parseHeader(row.header);
    return header === null
      ? []
      : [
          {
            id: String(row.id),
            header,
            fileHash: String(row.file_hash),
            importedAt: Number(row.imported_at),
          },
        ];
  });
}

/**
 * Every import as this release reads it, newest first: `listImports` less
 * the further identities of an import (row 018-79 R3,
 * `transfer-identities.ts`), which earlier releases list as imports.
 */
export function exportImports(store: Store): ImportRecord[] {
  const conn = readable(store);
  if (conn === null) return [];
  const identities = identityImports(conn);
  return listImports(store).filter((i) => !identities.has(i.id));
}

/**
 * By identity, the import it belongs to (`exportImports`); an import's own
 * id maps to itself only by its absence.
 */
export function importOfIdentity(store: Store): (id: string) => string {
  const conn = readable(store);
  const identities = conn === null ? new Map<string, string>() : identityImports(conn);
  return (id) => identities.get(id) ?? id;
}

/**
 * Spec 018 D4: each import's source label by id, read at the first ask, for
 * naming imported results; `null` for an import the store holds no row of.
 */
export function importSourceOf(store: Store): (importId: string) => string | null {
  let labels: Map<string, string> | undefined;
  return (importId) => {
    labels ??= new Map(listImports(store).map((i) => [i.id, sourceLabel(i.header)]));
    return labels.get(importId) ?? null;
  };
}

/**
 * The exported test files of `importId`, by project and path, at the key
 * the importing worktree stored their results at (`import_files`, as every
 * release since 0.1.431 reads it).
 */
export function importFiles(store: Store, importId: string): ImportFileRecord[] {
  const conn = readable(store);
  if (conn === null) return [];
  return conn
    .all("SELECT * FROM import_files WHERE import_id = ? ORDER BY project, path", importId)
    .map(toImportFile);
}

/**
 * Row 018-79 repair R3: the test files `importId`'s further identities hold,
 * each at the key a worktree's re-key put its results under that identity.
 */
export function identityFiles(store: Store, importId: string): ImportFileRecord[] {
  const conn = readable(store);
  if (conn === null || !hasIdentities(conn)) return [];
  return conn
    .all(
      `SELECT f.* FROM import_files f JOIN import_identities i ON i.id = f.import_id
       WHERE i.import_id = ? ORDER BY i.slot, f.project, f.path`,
      importId,
    )
    .map(toImportFile);
}

/**
 * Row 018-79 repair R1: the exported test files of `importId` as the export
 * holds them, by project and path; empty for an import an earlier release
 * made, whose `import_files` rows are all it has.
 */
export function exportedFiles(store: Store, importId: string): ImportFileRecord[] {
  const conn = readable(store);
  if (conn === null || !hasExported(conn)) return [];
  return conn
    .all("SELECT * FROM import_exported_files WHERE import_id = ? ORDER BY project, path", importId)
    .map(toImportFile);
}

/** Row 018-83: one import's rows of the listed test files, as `listedImportFiles` reads them. */
export interface ListedImportFiles {
  /** `importFiles`' rows, by project and path. */
  readonly stored: readonly ImportFileRecord[];
  /** `exportedFiles`' rows, by project and path. */
  readonly exported: readonly ImportFileRecord[];
  /** `identityFiles`' rows, by slot, then project and path. */
  readonly further: readonly ImportFileRecord[];
}

const NO_FILES: ListedImportFiles = { stored: [], exported: [], further: [] };

/** The rows of each `listed` test file, `importIds` among `ids` (`json_each`), in `order`. */
const LISTED = (from: string, ids: string, order: string) => `${from}
  WHERE ${ids} IN (SELECT value FROM json_each(?))
    AND (f.project, f.path) IN
      (SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?))
  ORDER BY ${order}`;

/**
 * Row 018-83 (025 D11): `importFiles`, `exportedFiles` and `identityFiles`
 * of each of `importIds` at once, limited in SQL to the test files `listed`
 * names: one look for the tables and one statement per table, whatever the
 * number of imports, each import's rows in its reader's order. An import
 * with no row of a listed file, or a store without a table, reads none.
 */
export function listedImportFiles(
  store: Store,
  importIds: readonly string[],
  listed: readonly TestFileRef[],
): (importId: string) => ListedImportFiles {
  let conn: Connection;
  try {
    conn = connectionOf(store);
  } catch {
    return () => NO_FILES;
  }
  const tables = new Set(
    conn
      .all(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN (SELECT value FROM json_each(?))",
        JSON.stringify([
          ...Object.keys(IMPORT_TABLES),
          "import_exported_files",
          "import_identities",
        ]),
      )
      .map((row) => String(row.name)),
  );
  if (!Object.keys(IMPORT_TABLES).every((t) => tables.has(t))) return () => NO_FILES;
  const ids = JSON.stringify(importIds);
  const files = JSON.stringify(listed.map((f) => [f.project, f.path]));
  const byImport = (rows: readonly Row[], of: string) => {
    const out = new Map<string, ImportFileRecord[]>();
    for (const row of rows) {
      const id = String(row[of]);
      const at = out.get(id) ?? [];
      at.push(toImportFile(row));
      out.set(id, at);
    }
    return out;
  };
  const read = (table: string) =>
    byImport(
      conn.all(
        LISTED(`SELECT f.* FROM ${table} f`, "f.import_id", "f.import_id, f.project, f.path"),
        ids,
        files,
      ),
      "import_id",
    );
  const stored = read("import_files");
  const exported = tables.has("import_exported_files") ? read("import_exported_files") : new Map();
  const further = !tables.has("import_identities")
    ? new Map<string, ImportFileRecord[]>()
    : byImport(
        conn.all(
          LISTED(
            `SELECT i.import_id AS identity_of, f.* FROM import_identities i
             JOIN import_files f ON f.import_id = i.id`,
            "i.import_id",
            "i.import_id, i.slot, f.project, f.path",
          ),
          ids,
          files,
        ),
        "identity_of",
      );
  return (id) => ({
    stored: stored.get(id) ?? [],
    exported: exported.get(id) ?? [],
    further: further.get(id) ?? [],
  });
}

/**
 * Row 018-84 (review 0.1.774 S1): the first id in `importIds` (which must be
 * in newest-first order) that holds at least one `import_files` row for a
 * file in `listed`, or `null` when none does. Avoids reading detail rows of
 * every older import when the absolute newest import has no file here.
 */
export function newestImportWithListedFiles(
  store: Store,
  importIds: readonly string[],
  listed: readonly TestFileRef[],
): string | null {
  if (importIds.length === 0 || listed.length === 0) return null;
  const conn = readable(store);
  if (conn === null) return null;
  const row = conn.get(
    `SELECT imp.value AS import_id
     FROM json_each(?) imp
     WHERE EXISTS (
       SELECT 1 FROM json_each(?) f
       JOIN import_files r
         ON r.import_id = imp.value
        AND r.project = f.value->>'$[0]'
        AND r.path = f.value->>'$[1]'
     )
     ORDER BY imp.key
     LIMIT 1`,
    JSON.stringify(importIds),
    JSON.stringify(listed.map((f) => [f.project, f.path])),
  );
  return row === null ? null : String(row.import_id);
}

function toImportFile(row: Row): ImportFileRecord {
  return {
    importId: String(row.import_id),
    project: String(row.project),
    path: String(row.path),
    key: String(row.key),
    environment: String(row.environment),
    closure: String(row.closure),
    observed: String(row.observed),
  };
}

/** A stored header, or `null` when it is not one this release reads. */
export function parseHeader(text: unknown): ExportHeader | null {
  if (typeof text !== "string") return null;
  try {
    const value: unknown = JSON.parse(text);
    return isHeader(value) ? value : null;
  } catch {
    return null;
  }
}

/** Whether `value` has an export header's shape. */
export function isHeader(value: unknown): value is ExportHeader {
  if (typeof value !== "object" || value === null) return false;
  const h = value as Record<string, unknown>;
  const source = h.source as Record<string, unknown> | null | undefined;
  return (
    typeof h.squealVersion === "string" &&
    typeof h.keyFormat === "number" &&
    (typeof h.commit === "string" || h.commit === null) &&
    typeof h.dirty === "boolean" &&
    typeof h.createdAt === "number" &&
    typeof source === "object" &&
    source !== null &&
    (source.kind === "local" || source.kind === "github")
  );
}
