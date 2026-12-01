import { readPolicy } from "../daemon/policy.js";
import type { WorktreeId } from "../types/common.js";
import type { StatusHeader } from "../types/status.js";
import { worktreeMetaKey } from "../types/store.js";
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

const owed = (header: StatusHeader) => header.testFilesListed === false;
