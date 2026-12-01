import { readCommitReport } from "../commit/store.js";
import { readPolicy } from "../daemon/policy.js";
import { groupTextsShown, readCommitLine } from "../state/groups.js";
import type { WorktreeId } from "../types/common.js";
import type { CommitLine } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { defineRow, KEEP } from "./session-rows/row.js";

/*
 * Spec 019 D5 step 3 (row 019-16): each commit report reaches a consumer
 * once, with its next tool call or prompt, and its one update once more
 * (row 019-22); a consumer that registers after it is not told an older
 * commit, only an update that comes after the registration. Row 019-38
 * (lessons Round 2 P8, option A): a Stop tells one no boundary told, with
 * its hold or as news, and a later Stop or boundary does not repeat it.
 * Only with a `checks` key (`groupTextsShown`): without one, a report is
 * marked told and nothing is said, so no text changes and no later
 * boundary reads the policy for it.
 */

/** `meta` key of the commit whose report each consumer of a worktree was last told. */
export function commitToldMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("commitTold", worktreeId);
}

export const commitToldRow = defineRow({
  name: "commitTold",
  key: commitToldMetaKey,
  parse: (stored): string | null => (typeof stored === "string" ? stored : null),
  stored: (value) => value,
  clear: "if-present",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ store, consumer, header }) =>
      header.commitLine === undefined
        ? KEEP
        : toldId(store, consumer.worktreeId, header.commitLine),
  },
  tell: {
    as: "news",
    probe: (at, told) => {
      const line = readCommitLine(at.store, at.consumer.worktreeId);
      if (line === undefined || told() === toldId(at.store, at.consumer.worktreeId, line)) {
        return null;
      }
      const root = at.store.worktrees.get(at.consumer.worktreeId)?.root;
      if (root !== undefined && groupTextsShown(readPolicy(root))) return { news: line };
      return { silently: toldId(at.store, at.consumer.worktreeId, line) };
    },
    next: (line, at) => toldId(at.store, at.consumer.worktreeId, line),
    part: () => ({ commitChanged: true as const }),
  },
});

/**
 * What a consumer told `line` was told: its commit, and `+` once the
 * report took its one update (row 019-22, D5 step 3), so the update is
 * news once. A report the store no longer holds is its commit's.
 */
function toldId(store: Store, worktreeId: WorktreeId, line: CommitLine): string {
  const report = readCommitReport(store.meta, worktreeId, line.commit);
  return report !== null && "updated" in report && report.updated === true
    ? `${line.commit}+`
    : line.commit;
}
