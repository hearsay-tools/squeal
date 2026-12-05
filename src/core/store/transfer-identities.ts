import { createHash } from "node:crypto";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import type { Connection } from "./connection.js";

/*
 * Row 018-79 repair R3 (review 0.1.754-r2 B1): an `import_files` row, once
 * written, never changes its key, environment or list, because a 0.1.753
 * status reader sharing the store reads an imported pass as current only
 * when the row of the import its provenance names holds the key it is at.
 * Worktrees in equal environments take one import id for an export
 * (`importIdHere`), yet their own lists can re-key a file to different
 * keys (D11). So each import has identities, slot 0 its own id and each
 * further slot a derived one, and a file's results go under the first
 * identity whose row of that file holds their key, else the first with no
 * row of it, which gets one. Each identity has its own `imports` row, which
 * the import's record slice writes, so 0.1.753 lists it; this release reads
 * every identity as its import (`exportImports`, `identityFiles`).
 *
 * The same key always finds the same identity, so importing the export again
 * over the same lists, or a list change back to an earlier key, adds none.
 * An import has at most `IMPORT_IDENTITIES`; a file with a key none of them
 * holds when every one holds another is not imported here: no row, no
 * results, its re-key recorded as refused for its list, and it runs locally.
 */

/** How many identities an import has at most: its own id and seven more. */
export const IMPORT_IDENTITIES = 8;

/**
 * By identity, the import it belongs to and its slot; an import's own id
 * has no row. Additive, made with the import tables (`ensureImportTables`).
 */
export const IDENTITY_TABLE = `
CREATE TABLE import_identities (
  id TEXT PRIMARY KEY,
  import_id TEXT NOT NULL,
  slot INTEGER NOT NULL,
  UNIQUE (import_id, slot)
) STRICT, WITHOUT ROWID;
`;

/** The id of `importId`'s identity in `slot`: its own id in slot 0. */
export function identityId(importId: string, slot: number): string {
  if (slot === 0) return importId;
  return createHash("sha256").update(`${importId}\nidentity ${slot}`).digest("hex").slice(0, 16);
}

/** Whether `conn`'s database holds `import_identities`. */
export function hasIdentities(conn: Connection): boolean {
  return (
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      "import_identities",
    ) !== null
  );
}

/**
 * The identity of `importId` that file `project`/`path`'s results at `key`
 * go under, its `import_identities` row written; `null` past
 * `IMPORT_IDENTITIES`. Inside the import's files slice, after
 * `ensureImportTables`; the caller writes the file's `import_files` row.
 */
export function identityFor(
  conn: Connection,
  importId: string,
  project: ProjectName,
  path: RelativePath,
  key: CheckKey,
): string | null {
  const ids = Array.from({ length: IMPORT_IDENTITIES }, (_, slot) => identityId(importId, slot));
  const held = new Map(
    conn
      .all(
        `SELECT import_id, key FROM import_files WHERE project = ? AND path = ?
           AND import_id IN (SELECT value FROM json_each(?))`,
        project,
        path,
        JSON.stringify(ids),
      )
      .map((row) => [String(row.import_id), String(row.key)]),
  );
  const slot = ids.findIndex((id) => held.get(id) === key);
  const free = slot === -1 ? ids.findIndex((id) => !held.has(id)) : slot;
  if (free === -1) return null;
  const id = ids[free] as string;
  if (free > 0) {
    conn.run(
      "INSERT OR IGNORE INTO import_identities (id, import_id, slot) VALUES (?, ?, ?)",
      id,
      importId,
      free,
    );
  }
  return id;
}

/** By identity, the import it belongs to; empty before the first second identity. */
export function identityImports(conn: Connection): Map<string, string> {
  if (!hasIdentities(conn)) return new Map();
  return new Map(
    conn
      .all("SELECT id, import_id FROM import_identities")
      .map((row) => [String(row.id), String(row.import_id)]),
  );
}
