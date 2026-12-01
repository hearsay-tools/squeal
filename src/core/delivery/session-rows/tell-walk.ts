import type { Delta } from "../../types/delivery.js";
import type { StatusHeader } from "../../types/status.js";
import type { Annotated } from "../attribution.js";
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
    if (!isSlotRow(row) || row.tell.as !== "state" || row.tell.heard === undefined) continue;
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
    readonly tell: Extract<AnySlotRow["tell"], { readonly as: "gated" }>;
    readonly change: unknown;
  }> = [];
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell.as !== "gated") continue;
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

/** News probed before deciding whether the delivery speaks (`readNews`). */
export interface News {
  readonly any: boolean;
  readonly items: ReadonlyMap<ListedRow, unknown>;
}

/** Result when a delivery carries no liveness or no news row has news. */
export const NO_NEWS: News = {
  any: false,
  items: new Map(),
};

/** Probes every `news` row in list order, recording any silent marks at once. */
export function readNews(at: Carried, rows: readonly ListedRow[] = SESSION_ROWS): News {
  const items = new Map<ListedRow, unknown>();
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell.as !== "news") continue;
    const result = row.tell.probe(at, () => readRow(at.store, at.consumer, row));
    if (result === null) continue;
    if ("silently" in result) {
      writeRow(at.store, at.consumer, row, result.silently);
    } else {
      items.set(row, result.news);
    }
  }
  return items.size === 0 ? NO_NEWS : { any: true, items };
}

/** Runs every `state` row's `silent` step in list order. */
export function tellSilent(at: Silent, rows: readonly ListedRow[] = SESSION_ROWS): void {
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell.as !== "state" || row.tell.silent === undefined) continue;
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
    if (!isSlotRow(row) || row.tell.as !== "state" || row.tell.spoken === undefined) continue;
    writeRow(
      at.store,
      at.consumer,
      row,
      row.tell.spoken(at, () => readRow(at.store, at.consumer, row)),
    );
  }
}

/** Result of `tellHeader`: the annotated entries, shown header, still-failing checks, and delta parts. */
export interface HeaderTold {
  readonly entries: Annotated["entries"];
  readonly shown: StatusHeader;
  readonly stillFailing: Annotated["stillFailing"];
  readonly parts: Partial<Delta>;
}

function runHeaderRow(
  at: Spoken,
  row: AnySlotRow,
  tell: Extract<AnySlotRow["tell"], { readonly as: "header" }>,
  header: StatusHeader,
): Partial<Delta> {
  const change = tell.changed(header, () => readRow(at.store, at.consumer, row));
  const write =
    tell.records === "spoken" || (tell.records === "changed-or-stop" && at.stop) || change !== null;
  if (write) writeRow(at.store, at.consumer, row, tell.next(header));
  return change !== null && tell.part !== undefined ? tell.part(change, at) : {};
}

/**
 * Records live-header rows, annotates the delivery against the live header,
 * then records shown-header rows and probed news rows in list order.
 */
export function tellHeader(
  at: Spoken,
  live: () => StatusHeader,
  annotate: (live: StatusHeader) => Annotated,
  news: News,
  rows: readonly ListedRow[] = SESSION_ROWS,
): HeaderTold {
  const liveHeader = live();
  let parts: Partial<Delta> = {};
  for (const row of rows) {
    if (!isSlotRow(row) || row.tell.as !== "header" || row.tell.from !== "live") continue;
    parts = { ...parts, ...runHeaderRow(at, row, row.tell, liveHeader) };
  }
  const annotated = annotate(liveHeader);
  for (const row of rows) {
    if (!isSlotRow(row)) continue;
    if (row.tell.as === "header" && row.tell.from === "shown") {
      parts = { ...parts, ...runHeaderRow(at, row, row.tell, annotated.header) };
    } else if (row.tell.as === "news" && news.items.has(row)) {
      const item = news.items.get(row);
      writeRow(at.store, at.consumer, row, row.tell.next(item, at));
      parts = { ...parts, ...row.tell.part(item) };
    }
  }
  return {
    entries: annotated.entries,
    shown: annotated.header,
    stillFailing: annotated.stillFailing,
    parts,
  };
}
