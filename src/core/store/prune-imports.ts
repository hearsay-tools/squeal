import { importMark } from "../types/state.js";
import type { Connection } from "./connection.js";
import type { PruneSlice } from "./prune.js";
import { deleteByKey, hasIndexes, worktreeIdsOf } from "./prune-keyed.js";
import { DELETE_BATCH } from "./prune-rules.js";

/*
 * Row 018-85 (spec 018 D3 and D11 as amended 2026-12-07): the prune of the
 * import tables, which until then grew with every import. The five tables
 * are additive (`imports.ts`, `transfer-identities.ts`,
 * `transfer-rekeys.ts`): every access first asks `sqlite_master` which of
 * them the store holds.
 *
 * An import is a group: its own id (the primary) and up to seven further
 * identities, each with its own `imports` row at the same `imported_at`.
 * A group goes as one, and only when none of these keeps it:
 *
 * - it is newer than the cutoff, or among the newest `KEPT_IMPORTS`
 *   primaries;
 * - a result is stored under an identity's mark (`results_by_worktree`);
 * - a registered worktree's re-key names an identity (`import_rekeys`);
 * - a registered worktree's known state came from an identity
 *   (`known_states.origin_worktree`), which no index holds: one scan per
 *   test.
 *
 * The groups are read outside the write lock. Each write transaction then
 * tests its group again, all four, and deletes at most `DELETE_BATCH` rows
 * of one child table (`import_files`, `import_rekeys`,
 * `import_exported_files`); the transaction that finds no child row left
 * deletes the group's `import_identities` and `imports` rows. A parent row
 * thus never goes while a child row of it stays: a prune cut off between
 * slices leaves a group the next prune finishes, never orphans. A re-import
 * that writes the group's rows again between two slices stores its results
 * under the marks, which the next slice's test sees.
 *
 * Then `import_rekeys` rows of worktrees no longer registered, whose import
 * is recorded and older than the cutoff (`squeal import` can re-key for a
 * worktree not registered yet and writes its `imports` row last, so an
 * in-flight or fresh import's rows stay).
 */

type Slices = Generator<PruneSlice, void, undefined>;

/** How many primary imports stay whatever their age: the newest. */
export const KEPT_IMPORTS = 5;

const TABLES = [
  "imports",
  "import_files",
  "import_exported_files",
  "import_rekeys",
  "import_identities",
] as const;

type ImportTable = (typeof TABLES)[number];
type Tables = ReadonlySet<ImportTable>;

/** Which of the import tables `conn`'s database holds. */
function tablesOf(conn: Connection): Tables {
  const rows = conn.all(
    "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN (SELECT value FROM json_each(?))",
    JSON.stringify(TABLES),
  );
  return new Set(rows.map((row) => String(row.name) as ImportTable));
}

/** The test an `imports` row is a primary by: no `import_identities` row names it. */
const primary = (t: Tables) =>
  t.has("import_identities") ? "id NOT IN (SELECT id FROM import_identities)" : "1";

/** The newest `KEPT_IMPORTS` primaries. */
const newest = (t: Tables) =>
  `SELECT id FROM imports WHERE ${primary(t)} ORDER BY imported_at DESC, id LIMIT ${KEPT_IMPORTS}`;

/** Expired primaries: older than the cutoff (the parameter) and not among the newest. */
const expired = (t: Tables) => `${primary(t)} AND imported_at < ? AND id NOT IN (${newest(t)})`;

/** Row 018-85: the import tables' prune: groups, dead worktrees' re-keys, then stale import guards. */
export function* dropImports(conn: Connection, cutoff: number): Slices {
  yield* dropExpiredGroups(conn, cutoff);
  yield* dropDeadRekeys(conn, cutoff);
  yield* dropExpiredImportGuards(conn, cutoff);
}

function* dropExpiredGroups(conn: Connection, cutoff: number): Slices {
  // Review 0.1.774 B4: skip group pruning until the creating opener installs `known_states_import_origin`.
  if (!conn.read(() => hasIndexes(conn, "known_states_import_origin"))) return;
  let groups: string[] = [];
  yield () => {
    groups = conn.read(() => prunableGroups(conn, cutoff));
    return false;
  };
  for (const id of groups) {
    let done = false;
    while (!done) {
      yield () => {
        const step = conn.transaction(() => groupStep(conn, id, cutoff));
        done = step.done;
        return step.removed > 0;
      };
    }
  }
}

/** The expired primaries nothing keeps, oldest first; outside the write lock. */
function prunableGroups(conn: Connection, cutoff: number): string[] {
  const t = tablesOf(conn);
  if (!t.has("imports")) return [];
  const ids = conn
    .all(`SELECT id FROM imports WHERE ${expired(t)} ORDER BY imported_at, id`, cutoff)
    .map((row) => String(row.id));
  if (ids.length === 0) return [];
  // Covering index search (`known_states_import_origin`), not a table scan.
  const held = new Set(
    conn
      .all(
        `SELECT DISTINCT k.origin_worktree FROM known_states k
         WHERE k.origin_worktree GLOB 'import:*'
           AND EXISTS (SELECT 1 FROM worktrees w WHERE w.id = k.worktree_id)`,
      )
      .map((row) => String(row.origin_worktree)),
  );
  return ids.filter((id) => {
    if (inFlight(conn, id, cutoff)) return false;
    const group = groupIds(conn, t, id);
    return !group.some((i) => held.has(importMark(i))) && !referencedByIndex(conn, t, group);
  });
}

/** Whether a sliced import of `id` is currently active within the retention window. */
function inFlight(conn: Connection, id: string, cutoff: number): boolean {
  const row = conn.get("SELECT value FROM meta WHERE key = ?", `importing:${id}`);
  return row !== null && Number(row.value) >= cutoff;
}

/** `id` and its further identities. */
function groupIds(conn: Connection, t: Tables, id: string): string[] {
  if (!t.has("import_identities")) return [id];
  const further = conn.all(
    "SELECT id FROM import_identities WHERE import_id = ? ORDER BY slot",
    id,
  );
  return [id, ...further.map((row) => String(row.id))];
}

/** Whether a result or a registered worktree's re-key names one of `ids`; by index. */
function referencedByIndex(conn: Connection, t: Tables, ids: readonly string[]): boolean {
  const result = conn.get(
    "SELECT 1 AS found FROM results WHERE worktree_id IN (SELECT value FROM json_each(?)) LIMIT 1",
    JSON.stringify(ids.map(importMark)),
  );
  if (result !== null) return true;
  if (!t.has("import_rekeys")) return false;
  // `CROSS JOIN` keeps `worktrees` outside: one search of the key per worktree.
  const rekey = conn.get(
    `SELECT 1 AS found FROM worktrees w CROSS JOIN import_rekeys r
       ON r.worktree_id = w.id AND r.import_id IN (SELECT value FROM json_each(?)) LIMIT 1`,
    JSON.stringify(ids),
  );
  return rekey !== null;
}

/** Whether a registered worktree's known state came from one of `ids`; uses `known_states_import_origin`. */
function referencedByState(conn: Connection, ids: readonly string[]): boolean {
  const state = conn.get(
    `SELECT 1 AS found FROM known_states k
     WHERE k.origin_worktree GLOB 'import:*'
       AND k.origin_worktree IN (SELECT value FROM json_each(?))
       AND EXISTS (SELECT 1 FROM worktrees w WHERE w.id = k.worktree_id)
     LIMIT 1`,
    JSON.stringify(ids.map(importMark)),
  );
  return state !== null;
}

/** One write transaction of a group's prune: what it deleted, and whether the group is through. */
interface GroupStep {
  readonly removed: number;
  readonly done: boolean;
}

/**
 * Tests group `id` again under the write lock, then deletes the next
 * `DELETE_BATCH` rows of its first child table that holds any; with none
 * left, its own rows. Inside the caller's transaction.
 */
function groupStep(conn: Connection, id: string, cutoff: number): GroupStep {
  const t = tablesOf(conn);
  const due = conn.get(`SELECT 1 AS found FROM imports WHERE id = ? AND ${expired(t)}`, id, cutoff);
  if (due === null || inFlight(conn, id, cutoff)) return { removed: 0, done: true };
  const ids = groupIds(conn, t, id);
  const kept = referencedByIndex(conn, t, ids) || referencedByState(conn, ids);
  if (kept) return { removed: 0, done: true };
  const list = JSON.stringify(ids);
  for (const sql of childDeletes(t)) {
    const n = conn.run(sql, list, DELETE_BATCH);
    if (n > 0) return { removed: n, done: false };
  }
  let removed = 0;
  if (t.has("import_identities")) {
    removed += conn.run("DELETE FROM import_identities WHERE import_id = ?", id);
  }
  removed += conn.run("DELETE FROM imports WHERE id IN (SELECT value FROM json_each(?))", list);
  conn.run("DELETE FROM meta WHERE key = ?", `importing:${id}`);
  return { removed, done: true };
}

/** Each child table's delete of at most a batch (2nd parameter) of the group's rows (1st, as JSON). */
function childDeletes(t: Tables): string[] {
  const byImport = (table: ImportTable) =>
    `DELETE FROM ${table} WHERE (import_id, project, path) IN (
       SELECT import_id, project, path FROM ${table}
       WHERE import_id IN (SELECT value FROM json_each(?)) LIMIT ?)`;
  const out: string[] = [];
  if (t.has("import_files")) out.push(byImport("import_files"));
  if (t.has("import_rekeys")) {
    // Keyed by worktree first: one search per worktree id it holds (`worktreeIdsOf`).
    out.push(`DELETE FROM import_rekeys WHERE (worktree_id, import_id, project, path) IN (
      SELECT r.worktree_id, r.import_id, r.project, r.path
      FROM (${worktreeIdsOf("import_rekeys")}) w CROSS JOIN import_rekeys r
        ON r.worktree_id = w.id AND r.import_id IN (SELECT value FROM json_each(?)) LIMIT ?)`);
  }
  if (t.has("import_exported_files")) out.push(byImport("import_exported_files"));
  return out;
}

/**
 * `import_rekeys` rows of a worktree no longer registered whose import is
 * recorded, older than the cutoff, and not actively re-importing (review
 * 0.1.774 B2), by key; each tested again under the lock by the worktree's
 * key, the import's, and the active `importing:<id>` guard. Requiring an
 * `imports` row older than `cutoff` also leaves an in-flight first-time
 * `squeal import` from an unregistered worktree untouched (its `imports`
 * row is written last).
 */
function* dropDeadRekeys(conn: Connection, cutoff: number): Slices {
  const t = conn.read(() => tablesOf(conn));
  if (!t.has("import_rekeys") || !t.has("imports")) return;
  const identityClause = t.has("import_identities")
    ? " OR m.key IN (SELECT 'importing:' || ii.import_id FROM import_identities ii WHERE ii.id = import_rekeys.import_id)"
    : "";
  const activeGuard = `NOT EXISTS (
    SELECT 1 FROM meta m
    WHERE (m.key = 'importing:' || import_rekeys.import_id${identityClause})
      AND CAST(m.value AS INTEGER) >= ?
  )`;
  yield* deleteByKey(conn, {
    table: "import_rekeys",
    key: ["worktree_id", "import_id", "project", "path"],
    search: `worktree_id NOT IN (SELECT id FROM worktrees)
      AND import_id IN (SELECT id FROM imports WHERE imported_at < ?)
      AND ${activeGuard}`,
    searchParams: [cutoff, cutoff],
    recheck: `NOT EXISTS (SELECT 1 FROM worktrees w WHERE w.id = import_rekeys.worktree_id)
      AND EXISTS (SELECT 1 FROM imports i
        WHERE i.id = import_rekeys.import_id AND i.imported_at < ?)
      AND ${activeGuard}`,
  });
}

/**
 * Review 0.1.774 N1: removes expired `importing:<id>` guards left behind by a
 * crashed first-time import whose `imports` row never landed; active guards
 * (`>= cutoff`) stay.
 */
function* dropExpiredImportGuards(conn: Connection, cutoff: number): Slices {
  yield* deleteByKey(conn, {
    table: "meta",
    key: ["key"],
    search: "key GLOB 'importing:*' AND CAST(value AS INTEGER) < ?",
    searchParams: [cutoff],
    recheck: "key GLOB 'importing:*' AND CAST(value AS INTEGER) < ?",
  });
}
