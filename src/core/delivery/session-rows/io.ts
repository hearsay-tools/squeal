import type { Consumer } from "../../types/delivery.js";
import type { SessionRowName, Store } from "../../types/store.js";
import { readSlot, slot, writeSlot } from "../slots.js";
import { CLEAR, KEEP, type Next, type OwnRow, type SessionRow } from "./row.js";

/*
 * Typed per-session slot storage (row 005-134). The only caller of `readSlot`
 * and `writeSlot` under `src/`. `readStored` and `writeStored` pass the raw
 * slot value for the few row functions whose store-call sequence cannot go
 * through parsed `readRow` / `writeRow` (`turn`'s Stop hold helpers); only a
 * row's own file calls them.
 */

/** Reads `consumer`'s parsed value from `row`. */
export function readRow<V, C>(store: Store, consumer: Consumer, row: SessionRow<V, C>): V {
  return row.parse(readSlot(store, row.key(consumer.worktreeId), consumer));
}

/**
 * Writes `next` to `consumer`'s slot in `row`. `KEEP` does nothing; `CLEAR` follows
 * `row.clear` (`"write"` writes `null`, `"if-present"` reads the slot first and writes
 * `null` only when present); a value writes `row.stored(next)`, merged with the
 * previous slot value when `row.merge` is defined.
 */
export function writeRow<V, C>(
  store: Store,
  consumer: Consumer,
  row: SessionRow<V, C>,
  next: Next<V>,
): void {
  if (next === KEEP) return;
  const key = row.key(consumer.worktreeId);
  if (next === CLEAR) {
    if (row.clear === "if-present" && readSlot(store, key, consumer) === undefined) return;
    writeSlot(store, key, consumer, null);
    return;
  }
  const encoded = row.stored(next);
  const value = row.merge ? row.merge(encoded, readSlot(store, key, consumer)) : encoded;
  writeSlot(store, key, consumer, value);
}

/** Reads `consumer`'s raw stored value from `row`. Only `row`'s own file calls this. */
export function readStored<V, C>(store: Store, consumer: Consumer, row: SessionRow<V, C>): unknown {
  return readSlot(store, row.key(consumer.worktreeId), consumer);
}

/** Writes a raw `value` (`null` clears) to `consumer`'s slot in `row`. Only `row`'s own file calls this. */
export function writeStored<V, C>(
  store: Store,
  consumer: Consumer,
  row: SessionRow<V, C>,
  value: unknown,
): void {
  writeSlot(store, row.key(consumer.worktreeId), consumer, value);
}

/** Forgets `consumer`'s slot from an own-writer row when the row declares `forget`. */
export function forgetOwnRow(store: Store, consumer: Consumer, row: OwnRow<SessionRowName>): void {
  row.forget?.(store, consumer.worktreeId, slot(consumer));
}
