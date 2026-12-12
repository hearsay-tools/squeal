import { DatabaseSync } from "node:sqlite";
import { constants, inflateRawSync } from "node:zlib";
import { byCodeUnit } from "./schema-dump.js";

/*
 * Row 032-03 (spec 032 D5): every row of one store as typed JSON, one line
 * per row: `{"db","table","row","decoded"?}`. `row` maps each column, in
 * declared order, to its stored value with SQLite's storage class:
 * `{"integer":n}`, `{"real":x}`, `{"text":s}`, `{"blob":"<hex>"}` or `null`.
 * `decoded` holds the decoded form of each encoded column that has one
 * (`ENCODED`). Tables in name order, rows in order of every column, so a
 * reader in another language makes the same lines from the same database.
 */

type Typed =
  | null
  | { readonly integer: number }
  | { readonly real: number }
  | { readonly text: string }
  | { readonly blob: string };

/**
 * How each encoded column decodes, by `db/table.column`:
 * - `json`: JSON text;
 * - `json-if-object`: JSON text when it parses to an object or array (a
 *   `meta` value, whose families differ), else no decoded form;
 * - `deflate-json`: raw deflate (no zlib header) of JSON text, inflated with
 *   a sync flush: a coverage piece ends byte-aligned, not with a final block
 *   (`src/core/code/coverage/parts.ts`).
 */
export const ENCODED: Readonly<Record<string, "json" | "json-if-object" | "deflate-json">> = {
  "store.sqlite/test_files.closure_paths": "json",
  "store.sqlite/meta.value": "json-if-object",
  "store.sqlite/revisions.changes": "json",
  "store.sqlite/runs.test_files": "json",
  "store.sqlite/checkpoints.test_files": "json",
  "store.sqlite/failure_texts.errors": "json",
  "store.sqlite/environments.descriptor": "json",
  // An import's header: JSON text (row 032-14's imports cases hold import rows).
  "store.sqlite/imports.header": "json-if-object",
  "store.sqlite/environment_walks.files": "json",
  "store.sqlite/environment_walks.roots": "json",
  "store.sqlite/environment_walks.imports": "deflate-json",
  "store.sqlite/test_file_imports.imports": "deflate-json",
  "store.sqlite/test_file_closure_paths.paths": "deflate-json",
  "store.sqlite/test_file_list_package_views.packages": "json",
  "store.sqlite/request_covered_files.files": "json",
  "code.sqlite/meta.value": "json-if-object",
  "code.sqlite/counts.functions": "json",
  "code.sqlite/counts.errors": "json",
  "code.sqlite/coverage.record": "deflate-json",
  "code.sqlite/coverage_parts.part": "deflate-json",
  "lint.sqlite/meta.value": "json-if-object",
  "lint.sqlite/results.findings": "json",
  "lint.sqlite/transitions.added": "json",
  "lint.sqlite/transitions.removed": "json",
};

/** Every row of the store file at `path`, as JSON lines; `seen` gains each `ENCODED` column found. */
export function dumpRows(name: string, path: string, seen: Set<string>): string[] {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return dumpDatabaseRows(name, db, seen);
  } finally {
    db.close();
  }
}

/** Every row of the open database `db`, dumped as store `name`. */
export function dumpDatabaseRows(name: string, db: DatabaseSync, seen: Set<string>): string[] {
  const tables = db
    .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
    .all()
    .map((row) => String(row.name))
    .sort(byCodeUnit);
  return tables.flatMap((table) => tableRows(db, name, table, seen));
}

function tableRows(db: DatabaseSync, name: string, table: string, seen: Set<string>): string[] {
  const columns = db
    .prepare("SELECT name FROM pragma_table_info(?) ORDER BY cid")
    .all(table)
    .map((row) => String(row.name));
  for (const column of columns) {
    if (ENCODED[`${name}/${table}.${column}`] !== undefined) seen.add(`${name}/${table}.${column}`);
  }
  const quoted = columns.map((c) => `"${c}"`);
  const select = columns.map((_, i) => `${quoted[i]} AS v${i}, typeof(${quoted[i]}) AS t${i}`);
  const order = quoted.map((_, i) => `v${i}`).join(", ");
  const statement = db.prepare(`SELECT ${select.join(", ")} FROM "${table}" ORDER BY ${order}`);
  statement.setReadBigInts(true);
  return statement.all().map((stored) => {
    const row: Record<string, Typed> = {};
    const decoded: Record<string, unknown> = {};
    columns.forEach((column, i) => {
      const value = typed(stored[`v${i}`], String(stored[`t${i}`]), `${name}/${table}.${column}`);
      row[column] = value;
      const decoding = ENCODED[`${name}/${table}.${column}`];
      if (decoding !== undefined && value !== null) {
        const form = decode(value, decoding, `${name}/${table}.${column}`);
        if (form !== undefined) decoded[column] = form;
      } else if (decoding === undefined) unlisted(value, `${name}/${table}.${column}`);
    });
    const line = { db: name, table, row, ...(Object.keys(decoded).length > 0 ? { decoded } : {}) };
    return JSON.stringify(line);
  });
}

/** Fails when an `ENCODED` entry names no column of the stores dumped (`seen`). */
export function assertEncodedColumns(seen: ReadonlySet<string>): void {
  const unknown = Object.keys(ENCODED).filter((column) => !seen.has(column));
  if (unknown.length > 0) throw new Error(`ENCODED names no such column: ${unknown.join(", ")}`);
}

function typed(value: unknown, storage: string, where: string): Typed {
  switch (storage) {
    case "null":
      return null;
    case "integer": {
      const n = Number(value as bigint);
      if (!Number.isSafeInteger(n))
        throw new Error(`${where}: integer ${value} is not exact in JSON`);
      return { integer: n };
    }
    case "real":
      return { real: Number(value) };
    case "text":
      return { text: String(value) };
    case "blob":
      return { blob: Buffer.from(value as Uint8Array).toString("hex") };
    default:
      throw new Error(`${where}: unknown storage class ${storage}`);
  }
}

function decode(value: Typed, decoding: string, where: string): unknown {
  if (value === null) return undefined;
  if (decoding === "deflate-json") {
    if (!("blob" in value)) throw new Error(`${where}: expected a blob`);
    const text = inflateRawSync(Buffer.from(value.blob, "hex"), {
      finishFlush: constants.Z_SYNC_FLUSH,
    }).toString("utf8");
    return JSON.parse(text);
  }
  if (!("text" in value)) throw new Error(`${where}: expected text`);
  if (decoding === "json") return JSON.parse(value.text);
  const parsed = parseObject(value.text);
  return parsed;
}

/** A text column outside `ENCODED` whose value reads as a JSON object or array fails the dump. */
function unlisted(value: Typed, where: string): void {
  if (value !== null && "text" in value && parseObject(value.text) !== undefined) {
    throw new Error(`${where}: holds JSON but is not in ENCODED`);
  }
}

function parseObject(text: string): unknown {
  if (!/^\s*[[{]/.test(text)) return undefined;
  try {
    const parsed: unknown = JSON.parse(text);
    return typeof parsed === "object" && parsed !== null ? parsed : undefined;
  } catch {
    return undefined;
  }
}
