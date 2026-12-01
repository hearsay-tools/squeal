import type { EpochMs, WorktreeId } from "../../types/common.js";
import type { Consumer } from "../../types/delivery.js";
import type { SessionRowName, Store } from "../../types/store.js";
import { park, type Resumed } from "../registered.js";
import { readRow } from "./io.js";
import { SESSION_ROWS } from "./list.js";
import type { ListedRow, OwnRow } from "./row.js";

/*
 * End-of-session moment, builders and `AtEnd` declaration type (row 005-135).
 * `Departure` is branded with a private symbol so only `departed` (after
 * parking and unregistering) and `expired` (after the 12-hour expiry) build
 * one; `endRows` requires a `Departure`.
 */

const DEPARTURE: unique symbol = Symbol("session-row:departure");

/** Moment built after parking and unregistering (`departed`), or on 12-hour expiry (`expired`). */
export interface Departure {
  readonly [DEPARTURE]: true;
  readonly moment: "departure";
  readonly kind: "drop" | "expire";
  readonly store: Store;
  readonly consumer: Consumer;
}

export type AtEnd<V> =
  | {
      readonly clears: true;
      readonly parks?: (value: V) => Partial<Resumed>;
      readonly after?: (store: Store, worktreeId: WorktreeId) => void;
    }
  | { readonly with: SessionRowName }
  | { readonly park: "itself" | "moved-into" | "kept-beside"; readonly why: string }
  | { readonly left: string };

type SlotRow = Exclude<ListedRow, OwnRow<SessionRowName>>;

function isSlotRow(row: ListedRow): row is SlotRow {
  return "parse" in row;
}

/**
 * Reads every row whose `end` parks fields into the parked registration, in
 * list order. Throws if two rows claim the same parked field.
 */
export function collectParked(
  store: Store,
  consumer: Consumer,
  rows: readonly ListedRow[] = SESSION_ROWS,
): Resumed {
  const claimed = new Map<string, SessionRowName>();
  let parked: Partial<Resumed> = {};
  for (const row of rows) {
    if (!isSlotRow(row)) continue;
    if (!("clears" in row.end) || row.end.parks === undefined) continue;
    const part = row.end.parks(readRow(store, consumer, row));
    for (const field of Object.keys(part)) {
      const owner = claimed.get(field);
      if (owner !== undefined) {
        throw new Error(`parked field "${field}" is claimed by both "${owner}" and "${row.name}"`);
      }
      claimed.set(field, row.name);
    }
    parked = { ...parked, ...part };
  }
  return {
    said: parked.said ?? false,
    uncovered: parked.uncovered ?? [],
    editsSince: parked.editsSince ?? null,
  };
}

/**
 * Parks `consumer`'s registration with every row's parked fields, unregisters
 * `consumer`, and returns the `Departure` moment for `endRows`. Call inside a
 * transaction.
 */
export function departed(
  store: Store,
  consumer: Consumer,
  at: EpochMs,
  rows: readonly ListedRow[] = SESSION_ROWS,
): Departure {
  park(store, consumer, at, collectParked(store, consumer, rows));
  store.consumers.unregister(consumer);
  return { [DEPARTURE]: true, moment: "departure", kind: "drop", store, consumer };
}

/**
 * Builds a `Departure` moment for a consumer `store.consumers.expire` already
 * removed, with nothing parked. Call inside the expiry's transaction.
 */
export function expired(store: Store, consumer: Consumer): Departure {
  return { [DEPARTURE]: true, moment: "departure", kind: "expire", store, consumer };
}
