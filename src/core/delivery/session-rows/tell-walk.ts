import type { Delta } from "../../types/delivery.js";
import type { StatusHeader } from "../../types/status.js";
import type { Carried, Heard, Silent, Spoken } from "./at-tell.js";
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

/** Result of `tellGated`: whether any gated row spoke, and its delta parts against the shown header. */
export interface Gated {
  readonly told: boolean;
  readonly parts: (shown: StatusHeader) => Partial<Delta>;
}

/** Result when a delivery carries no liveness or no gated row spoke. */
export const NOTHING_GATED: Gated = {
  told: false,
  parts: () => ({}),
};

/**
 * Probes every `gated` row in list order, applies the one Stop gate over their
 * `actsAtStop` predicates, and records every told change in list order.
 */
export function tellGated(
  at: Carried,
  withNews: { readonly transitions: boolean },
  rows: readonly ListedRow[] = SESSION_ROWS,
): Gated {
  const probed: Array<{
    readonly row: AnySlotRow;
    readonly tell: Extract<NonNullable<AnySlotRow["tell"]>, { readonly as: "gated" }>;
    readonly change: unknown;
  }> = [];
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell?.as !== "gated") continue;
    const change = row.tell.probe(at, () => readRow(at.store, at.consumer, row));
    if (change !== null) probed.push({ row, tell: row.tell, change });
  }
  if (probed.length === 0) return NOTHING_GATED;
  if (
    at.stop &&
    !withNews.transitions &&
    !probed.some(({ tell, change }) => tell.actsAtStop(change))
  ) {
    return NOTHING_GATED;
  }
  for (const { row, tell, change } of probed) {
    writeRow(at.store, at.consumer, row, tell.next(change));
  }
  return {
    told: true,
    parts: (shown) => {
      let merged: Partial<Delta> = {};
      for (const { tell, change } of probed) {
        merged = { ...merged, ...tell.part(change, shown) };
      }
      return merged;
    },
  };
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
