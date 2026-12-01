import { readPolicy } from "../daemon/policy.js";
import type { WorktreeId } from "../types/common.js";
import type { Consumer, Delta } from "../types/delivery.js";
import type { StatusHeader } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow } from "./session-rows/row.js";

/*
 * Row 011-205 (C5 as amended): a consumer whose registration header said the
 * daemon had not listed the test files is owed the full counts. Its first
 * delivery after the listing, news or Stop, carries them once: the current
 * and inherited counts, the test files without checks, and that a
 * lookup-only baseline queued none of them. Cezar session d0412a5f read
 * "Test files without checks: 97 unknown" and never learned that 921 test
 * files were current, most of them inherited.
 */

/** `meta` key of the consumers of a worktree owed the counts after the listing. */
export function countsOwedMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("countsOwed", worktreeId);
}

export const countsOwedRow = defineRow({
  name: "countsOwed",
  key: countsOwedMetaKey,
  parse: (stored): boolean => stored === true,
  stored: (value) => (value ? true : null),
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => (owed(header) ? true : CLEAR),
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => (!owed(header) && told() ? true : null),
    records: "changed",
    next: () => CLEAR,
    part: (_change, at) => {
      const root = at.store.worktrees.get(at.consumer.worktreeId)?.root;
      const lookupOnly = root !== undefined && readPolicy(root).baseline.onStart === "lookup-only";
      return { countsOwed: { lookupOnly } };
    },
  },
});

/** At registration: `consumer` is owed the counts when `header` says the test files are not listed. Call inside a transaction. */
export function oweCounts(store: Store, consumer: Consumer, header: StatusHeader): void {
  writeRow(store, consumer, countsOwedRow, owed(header) ? true : CLEAR);
}

/** Forgets what `consumer` is owed. Call inside a transaction. */
export function forgetCounts(store: Store, consumer: Consumer): void {
  writeRow(store, consumer, countsOwedRow, CLEAR);
}

/** Whether `consumer` is owed the counts: it registered before the listing and no delivery carried them yet. */
export function owesCounts(store: Store, consumer: Consumer): boolean {
  return readRow(store, consumer, countsOwedRow);
}

/**
 * At a delivery: `Delta.countsOwed` when `consumer` is owed the counts and
 * `header` is listed, which pays them; nothing otherwise. Call inside a
 * transaction.
 */
export function payCounts(
  store: Store,
  consumer: Consumer,
  header: StatusHeader,
): Pick<Delta, "countsOwed"> {
  if (owed(header) || !owesCounts(store, consumer)) return {};
  writeRow(store, consumer, countsOwedRow, CLEAR);
  const root = store.worktrees.get(consumer.worktreeId)?.root;
  const lookupOnly = root !== undefined && readPolicy(root).baseline.onStart === "lookup-only";
  return { countsOwed: { lookupOnly } };
}

const owed = (header: StatusHeader) => header.testFilesListed === false;
