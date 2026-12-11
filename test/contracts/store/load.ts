import { DatabaseSync, type SQLInputValue } from "node:sqlite";

/*
 * Row 032-03 (spec 032 D5): the loading procedure a reader in another
 * language follows (`README.md`), in TypeScript, so the store test proves
 * the two files load back to the same dump. Per store section of
 * `schema.sql`: its pragmas and `CREATE TABLE` entries, then its rows from
 * `rows.jsonl` (`sqlite_sequence` last, replacing the counters the inserts
 * set), then its indexes and triggers. Rows go in before the
 * triggers: a trigger fired by the load would write `meta` and
 * `state_born` rows of its own beside the dumped ones.
 */

/** One store's section of `schema.sql`, split into entries (a blank line ends one). */
export interface SchemaSection {
  readonly name: string;
  /** Pragmas and tables, in file order. */
  readonly tables: readonly string[];
  /** Indexes, triggers and views, in file order. */
  readonly rest: readonly string[];
}

export function schemaSections(schema: string): SchemaSection[] {
  const sections: SchemaSection[] = [];
  for (const part of schema.split(/^-- database: /m).slice(1)) {
    const [name = "", ...lines] = part.split("\n");
    const entries = lines
      .join("\n")
      .split(/\n\s*\n/)
      .map((entry) => withoutComments(entry))
      .filter((entry) => entry !== "");
    const isTable = (entry: string) => /^(PRAGMA|CREATE TABLE)\b/.test(entry);
    sections.push({
      name,
      tables: entries.filter(isTable),
      rest: entries.filter((entry) => !isTable(entry)),
    });
  }
  return sections;
}

function withoutComments(entry: string): string {
  return entry
    .split("\n")
    .filter((line) => !line.startsWith("--"))
    .join("\n")
    .trim();
}

type TypedValue = null | Readonly<Record<string, number | string>>;

interface DumpedRow {
  readonly db: string;
  readonly table: string;
  readonly row: Readonly<Record<string, TypedValue>>;
}

/** An in-memory database holding `section`'s schema and its rows of `rows` (JSON lines). */
export function loadSection(section: SchemaSection, rows: string): DatabaseSync {
  const db = new DatabaseSync(":memory:");
  for (const entry of section.tables) db.exec(entry);
  const own = rows
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as DumpedRow)
    .filter((dumped) => dumped.db === section.name);
  for (const dumped of own) if (dumped.table !== SEQUENCE) insert(db, dumped);
  // The inserts above set each counter to its table's largest id; the dumped
  // counter can be larger (a deleted newest row), so it replaces them.
  if (own.some((dumped) => dumped.table === SEQUENCE)) db.exec(`DELETE FROM ${SEQUENCE}`);
  for (const dumped of own) if (dumped.table === SEQUENCE) insert(db, dumped);
  for (const entry of section.rest) db.exec(entry);
  return db;
}

/** SQLite's `AUTOINCREMENT` counters: filled by an insert, so loaded last. */
const SEQUENCE = "sqlite_sequence";

function insert(db: DatabaseSync, dumped: DumpedRow): void {
  const columns = Object.keys(dumped.row);
  const sql = `INSERT INTO "${dumped.table}" (${columns.map((c) => `"${c}"`).join(", ")})
    VALUES (${columns.map(() => "?").join(", ")})`;
  db.prepare(sql).run(...columns.map((c) => bound(dumped.row[c] ?? null)));
}

function bound(value: TypedValue): SQLInputValue {
  if (value === null) return null;
  if ("integer" in value) return BigInt(value.integer as number);
  if ("real" in value) return value.real as number;
  if ("text" in value) return value.text as string;
  if ("blob" in value) return Buffer.from(value.blob as string, "hex");
  throw new Error(`rows.jsonl: unknown value ${JSON.stringify(value)}`);
}
