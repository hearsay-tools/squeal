import type { DatabaseSync } from "node:sqlite";
import { onTestFinished } from "vitest";
import { observeWrites } from "../../src/core/store/connection.js";

/*
 * Row 025-51 (spec 025 D15): the rows each store table took, counted by a
 * temporary trigger per table and statement kind on every connection that
 * writes in this thread while counting (`observeWrites`, told at each write
 * transaction's `BEGIN IMMEDIATE`). Temporary triggers live in the
 * connection's own `temp` schema: the store's file and other connections
 * never see them. An `INSERT OR REPLACE` of an existing row counts as a
 * `DELETE` and an `INSERT`, as the store's write does.
 */

/** Row writes by `"<table> <INSERT|UPDATE|DELETE>"`. */
export type RowWrites = Map<string, number>;

export interface RowCounter {
  /** The rows written since the last `take`, and starts counting again. */
  take(): RowWrites;
  /** Stops counting; done after the test in any case. */
  stop(): void;
}

const armed = new WeakSet<DatabaseSync>();

function arm(db: DatabaseSync): void {
  if (armed.has(db)) return;
  armed.add(db);
  db.exec("CREATE TEMP TABLE IF NOT EXISTS row_writes (t TEXT, op TEXT)");
  const tables = db
    .prepare(
      "SELECT name FROM main.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
    )
    .all() as { name: string }[];
  for (const { name } of tables) {
    for (const op of ["INSERT", "UPDATE", "DELETE"]) {
      db.exec(
        `CREATE TEMP TRIGGER IF NOT EXISTS "row_writes_${name}_${op}" AFTER ${op} ON main."${name}"
           BEGIN INSERT INTO row_writes VALUES ('${name}', '${op}'); END`,
      );
    }
  }
}

/** Counts every row the store connections of this thread write until `stop`. */
export function countRowWrites(): RowCounter {
  let counts: RowWrites = new Map();
  observeWrites((db) => {
    arm(db);
    return () => {
      const rows = db.prepare("SELECT t, op, count(*) AS n FROM row_writes GROUP BY t, op").all();
      for (const row of rows as { t: string; op: string; n: number }[]) {
        const id = `${row.t} ${row.op}`;
        counts.set(id, (counts.get(id) ?? 0) + row.n);
      }
      db.exec("DELETE FROM row_writes");
    };
  });
  const stop = () => observeWrites(null);
  onTestFinished(stop);
  return {
    take: () => {
      const taken = counts;
      counts = new Map();
      return taken;
    },
    stop,
  };
}

/** The rows `writes` holds for `table`, every statement kind. */
export function rowsOf(writes: RowWrites, table: string): number {
  let n = 0;
  for (const [id, count] of writes) if (id.startsWith(`${table} `)) n += count;
  return n;
}
