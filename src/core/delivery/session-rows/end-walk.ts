import type { SessionRowName } from "../../types/store.js";
import type { Departure } from "./at-end.js";
import { forgetOwnRow, writeRow } from "./io.js";
import { SESSION_ROWS } from "./list.js";
import { CLEAR, type ListedRow, type OwnRow } from "./row.js";

/*
 * End-of-session walk over `SESSION_ROWS` (rows 005-135, 005-138). Clears
 * every row whose `end` says `clears: true`, followed immediately by any row
 * declaring `with: <row.name>`, then calls the row's `after` hook (the re-key
 * prune). At the 12-hour expiry, an own-writer row declaring `park: "kept-beside"`
 * (`registeredKeys`) is removed via its `forget`; `park: "moved-into"` (`registered`)
 * is left so Stop for a session that comes back after the expiry reads the same
 * row before it registers again, and `park: "itself"` (`registeredLeft`) is never
 * cleared at an end.
 */

type SlotRow = Exclude<ListedRow, OwnRow<SessionRowName>>;

function isSlotRow(row: ListedRow): row is SlotRow {
  return "parse" in row;
}

/**
 * Clears `at.consumer`'s per-session rows in `SESSION_ROWS` order.
 * Call inside the drop or 12-hour expiry transaction after building `at`
 * with `departed` or `expired`.
 */
export function endRows(at: Departure, rows: readonly ListedRow[] = SESSION_ROWS): void {
  const { store, consumer } = at;
  for (const row of rows) {
    if (!isSlotRow(row)) {
      if (at.kind === "expire" && "park" in row.end && row.end.park === "kept-beside") {
        forgetOwnRow(store, consumer, row);
      }
      continue;
    }
    if (!("clears" in row.end)) continue;
    writeRow(store, consumer, row, CLEAR);
    for (const companion of rows) {
      if (isSlotRow(companion) && "with" in companion.end && companion.end.with === row.name) {
        writeRow(store, consumer, companion, CLEAR);
      }
    }
    row.end.after?.(store, consumer.worktreeId);
  }
}
