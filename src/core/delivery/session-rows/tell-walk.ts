import type { Heard, Silent, Spoken } from "./at-tell.js";
import { readRow, writeRow } from "./io.js";
import { SESSION_ROWS } from "./list.js";
import type { ListedRow, SessionRow } from "./row.js";

/*
 * Tell-sequence walks over `SESSION_ROWS` (row 005-137).
 * Each pass visits rows in list order and reads a slot only when the row's
 * own step invokes its lazy reader thunk.
 */

// biome-ignore lint/suspicious/noExplicitAny: matches `ListedRow`; each row's value flows only to that row's own functions
type AnySlotRow = SessionRow<any, any>;

function isSlotRow(row: ListedRow): row is AnySlotRow {
  return "parse" in row;
}

/** Runs every `state` row's `heard` step in list order. */
export function tellHeard(at: Heard, rows: readonly ListedRow[] = SESSION_ROWS): void {
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell?.as !== "state" || row.tell.heard === undefined) continue;
    writeRow(
      at.store,
      at.consumer,
      row,
      row.tell.heard(at, () => readRow(at.store, at.consumer, row)),
    );
  }
}

/** Runs every `state` row's `silent` step in list order. */
export function tellSilent(at: Silent, rows: readonly ListedRow[] = SESSION_ROWS): void {
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell?.as !== "state" || row.tell.silent === undefined) continue;
    writeRow(
      at.store,
      at.consumer,
      row,
      row.tell.silent(at, () => readRow(at.store, at.consumer, row)),
    );
  }
}

/** Runs every `state` row's `spoken` step in list order. */
export function tellSpoken(at: Spoken, rows: readonly ListedRow[] = SESSION_ROWS): void {
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell?.as !== "state" || row.tell.spoken === undefined) continue;
    writeRow(
      at.store,
      at.consumer,
      row,
      row.tell.spoken(at, () => readRow(at.store, at.consumer, row)),
    );
  }
}
