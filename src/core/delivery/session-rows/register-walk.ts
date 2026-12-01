import type { RegistrationMoment } from "./at-registration.js";
import { readRow, writeRow } from "./io.js";
import { SESSION_ROWS } from "./list.js";
import type { ListedRow, SessionRow } from "./row.js";

/*
 * Registration walk over `SESSION_ROWS` (row 005-136). Each phase runs in list
 * order the step of every row whose `registration.at` matches `at.phase`,
 * reading the slot only when a step calls `current()`.
 */

function isSlotRow(row: ListedRow): row is SessionRow<unknown, unknown> {
  return "parse" in row;
}

/** Runs, in `SESSION_ROWS` order, every row's registration step for `at.phase`. */
export function registerRows(at: RegistrationMoment): void {
  for (const row of SESSION_ROWS) {
    if (!isSlotRow(row)) continue;
    runStep(row, at);
  }
}

function runStep(row: SessionRow<unknown, unknown>, at: RegistrationMoment): void {
  const reg = row.registration;
  if (!("at" in reg) || reg.at === "take-up" || reg.at !== at.phase) return;
  const current = () => readRow(at.store, at.consumer, row);
  if (reg.at === "opened" && at.phase === "opened") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  } else if (reg.at === "stated" && at.phase === "stated") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  } else if (reg.at === "seeded" && at.phase === "seeded") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  } else if (reg.at === "headed" && at.phase === "headed") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  } else if (reg.at === "resumed" && at.phase === "resumed") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  } else if (reg.at === "closing" && at.phase === "closing") {
    writeRow(at.store, at.consumer, row, reg.next(at, current));
  }
}
