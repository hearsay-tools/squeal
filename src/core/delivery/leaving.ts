import { isRecord } from "../fs/json.js";
import type { EpochMs, WorktreeId } from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { readStored, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow } from "./session-rows/row.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow, KEEP } from "./session-rows/row.js";
import { readAll } from "./slots.js";

/*
 * Task 001-416: SubagentStop unregisters its consumer only after it waited
 * for pending checks and delivered, inside a 2 s hook timeout; under load
 * the harness kills it first and the registration outlives the subagent. So
 * the hook marks the consumer leaving before it waits. A block clears the
 * mark, since the subagent goes on, and so does any later boundary of the
 * consumer, its registration and every PreToolUse included (review 001-423,
 * B1); the daemon drops a consumer whose mark is older than
 * `LEAVING_GRACE_MS` (`dropLeft`).
 */

/** When a consumer was marked leaving. */
export interface LeavingMark {
  readonly at: EpochMs;
}

/** `meta` key of a worktree's leaving marks. */
export function leavingMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("leaving", worktreeId);
}

export const leavingRow = defineRow({
  name: "leaving",
  key: leavingMetaKey,
  parse: (stored): LeavingMark | null =>
    isRecord(stored) && typeof stored.at === "number" ? { at: stored.at } : null,
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "opened",
    next: () => CLEAR,
  tell: {
    as: "state",
    heard: (at) => (at.stop ? KEEP : CLEAR),
  },
});

/** Marks `consumer` leaving at `at`; `null` clears the mark. Call inside a transaction. */
export function markLeaving(store: Store, consumer: Consumer, at: EpochMs | null): void {
  writeRow(store, consumer, leavingRow, at === null ? CLEAR : { at });
}

/** Whether `consumer` is marked leaving. Reads only. */
export function isLeaving(store: Store, consumer: Consumer): boolean {
  // Any stored value is a mark, also one this release cannot read (review 0.1.712 B1).
  return readStored(store, consumer, leavingRow) !== undefined;
}

/** When each marked consumer of `worktreeId` was marked, by slot. */
export function leavingMarks(store: Store, worktreeId: WorktreeId): ReadonlyMap<string, EpochMs> {
  const marks = new Map<string, EpochMs>();
  for (const [name, value] of Object.entries(readAll(store, leavingMetaKey(worktreeId)))) {
    if (isRecord(value) && typeof value.at === "number") marks.set(name, value.at);
  }
  return marks;
}
