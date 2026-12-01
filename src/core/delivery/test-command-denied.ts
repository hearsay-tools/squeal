import type { WorktreeId } from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { readStored, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow, KEEP } from "./session-rows/row.js";

/*
 * Spec 005 D8 step 4 (row 005-138): a test command is denied at most once per
 * run of a session. One slot per consumer, holding the revision of its deny:
 * the mark ends with the session (unregister or 12-hour expiry clears it), and
 * a registration at a session start (`atStart: true`) clears it; compaction
 * does not.
 */

/** `meta` key of a worktree's consumers already denied a test command. */
export function testCommandDeniedMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("testCommandDenied", worktreeId);
}

export const testCommandDeniedRow = defineRow({
  name: "testCommandDenied",
  key: testCommandDeniedMetaKey,
  parse: (stored): number | null => (typeof stored === "number" ? stored : null),
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "opened",
    next: (o) => (o.options.atStart === true ? CLEAR : KEEP),
  },
  tell: { as: "outside", writer: "the hook before a tool call" },
});

/** Whether `consumer` was denied a test command before. */
export function testCommandDenied(store: Store, consumer: Consumer): boolean {
  // Any stored value is a deny, also one this release cannot read (review 0.1.712 B1).
  return readStored(store, consumer, testCommandDeniedRow) !== undefined;
}

/** Records that `consumer` was denied a test command at `revision`. Call inside a transaction. */
export function recordTestCommandDenied(store: Store, consumer: Consumer, revision: number): void {
  writeRow(store, consumer, testCommandDeniedRow, revision);
}
