import { DatabaseSync } from "node:sqlite";

/*
 * Row 032-03 (spec 032 D5): one store's schema as `schema.sql` holds it.
 * Its persistent pragmas first, then every `sqlite_schema` entry ordered by
 * type (tables, indexes, triggers, views: an order that loads) and name.
 * Each statement is SQLite's own text, as a reader of `sqlite_schema` sees
 * it, ended by `;`. An entry SQLite makes itself (`sqlite_sequence`, an
 * automatic index) is a comment: it cannot be created by a statement.
 */

/** The pragmas a store's file keeps; connection pragmas (`synchronous`, `busy_timeout`) are not on disk. */
const FILE_PRAGMAS = ["application_id", "auto_vacuum", "encoding", "page_size", "user_version"];

const TYPE_ORDER = ["table", "index", "trigger", "view"];

/** The schema section of the store file at `path`, read on a connection of its own. */
export function dumpSchema(name: string, path: string): string[] {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    const lines = [`-- database: ${name}`];
    for (const pragma of FILE_PRAGMAS) {
      const value = Object.values(db.prepare(`PRAGMA ${pragma}`).get() ?? {})[0];
      lines.push(`PRAGMA ${pragma} = ${typeof value === "string" ? `'${value}'` : String(value)};`);
    }
    const journal = Object.values(db.prepare("PRAGMA journal_mode").get() ?? {})[0];
    lines.push(
      `-- journal_mode = ${String(journal)} (the file's; an in-memory copy cannot take it)`,
    );
    const entries = db
      .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema")
      .all()
      .map((row) => ({
        type: String(row.type),
        name: String(row.name),
        table: String(row.tbl_name),
        sql: row.sql === null ? null : String(row.sql),
      }))
      .sort((a, b) => typeRank(a.type) - typeRank(b.type) || byCodeUnit(a.name, b.name));
    for (const entry of entries) {
      lines.push("");
      if (entry.sql === null || entry.name === "sqlite_sequence") {
        lines.push(`-- ${entry.type} ${entry.name} on ${entry.table}: made by SQLite itself`);
        if (entry.sql !== null) lines.push(...entry.sql.split("\n").map((l) => `--   ${l}`));
      } else {
        // A blank line ends an entry (`load.ts`), so none may hold one.
        if (/\n\s*\n/.test(entry.sql))
          throw new Error(`${name} ${entry.name}: a blank line in its SQL`);
        lines.push(`${entry.sql.trim()};`);
      }
    }
    return lines;
  } finally {
    db.close();
  }
}

function typeRank(type: string): number {
  const rank = TYPE_ORDER.indexOf(type);
  if (rank === -1) throw new Error(`sqlite_schema: unknown entry type ${type}`);
  return rank;
}

/** Code-unit order, as SQLite's `BINARY` collation and Rust's `str` order compare. */
export function byCodeUnit(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
