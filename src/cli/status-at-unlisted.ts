import { listingDone } from "../core/daemon/at-asks.js";
import {
  leaseWaitOf,
  leaseWaitUnlisted,
  readRemoteSummary,
  remoteDormant,
} from "../core/status/remote-status.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import { listingOutage, outageText } from "./remote-outage-text.js";
import { keptAlive } from "./status-at-now-ask.js";
import { syncDaemon } from "./status-sync.js";

/*
 * Row 023-94 (issue #329; spec 023 D7.3, D7.6, spec 026 D14.6, D21.4): a
 * commit daemon whose listing never completed (its remote is dormant, or a
 * stack waits for a lease, or the remote was refused or lost) lists no
 * test file; that is no listing that excludes a file. Its reason is read
 * from what the daemon stored, with the texts plain `squeal status` uses,
 * and ends with the retry, which is the call itself: `squeal proof`,
 * `status --at --run` and `status --at --wait` wake the daemon again
 * (`wakeCommit`). `no runner lists it` stays for a completed listing.
 */

/** How often a waking sync polls a daemon that has not answered yet. */
const WAKE_POLL_MS = 250;

/**
 * What a commit daemon's dormant remote reads: `dormantUnlisted` names a
 * code edit and `squeal run`, neither of which reaches a commit daemon, so
 * here the retry alone says what wakes it. A lease wait reads as plain
 * status says it (D21.4).
 */
export const COMMIT_DORMANT = "tests not listed: remote dormant";

/**
 * Why the commit daemon of `id` lists none of its test files while its
 * remote is dormant or a stack waits for a lease, ending with `retry`;
 * `null` once its listing completed, or with no dormant remote recorded.
 */
export function dormantWhy(main: Store, id: WorktreeId, retry: string): string | null {
  if (listingDone(main, id)) return null;
  const summary = readRemoteSummary(main, id);
  if (!remoteDormant(summary)) return null;
  const pools = leaseWaitOf(summary);
  return `${pools === null ? COMMIT_DORMANT : leaseWaitUnlisted(pools)}; ${retry}`;
}

/**
 * `dormantWhy`, else the remote outage the daemon recorded while it lists
 * nothing (refused or lost under `whenLost: "not-run"`, `outageText`),
 * ending with `retry`; `null` when neither is recorded.
 */
export function unlistedWhy(main: Store, id: WorktreeId, retry: string): string | null {
  const dormant = dormantWhy(main, id, retry);
  if (dormant !== null || listingDone(main, id)) return dormant;
  const outage = listingOutage(main, id, main.testFileKeys.list(id));
  return outage === null ? null : `tests not listed: ${outageText(outage)}; ${retry}`;
}

/** The retry of a proof: the call itself, which wakes the commit daemon again. */
export const PROOF_RETRY = "run the same squeal proof again to wake it";

/** The retry of `status --at --run`: the call itself, which wakes the commit daemon again. */
export const RUN_RETRY = "run the same squeal status --at --run again to wake it";

/**
 * Row 023-94: wakes the commit daemon of `tree` with a waiting sync of
 * `paths` (spec 026 D14.5: a wait on a test-relevant path wakes a dormant
 * remote or a deferred runner, and the answer waits for the listing), by
 * `deadline` (epoch ms). A plain `status --at` read never calls it.
 */
export async function wakeCommit(
  tree: AbsolutePath,
  paths: readonly RelativePath[],
  deadline: number,
): Promise<void> {
  if (paths.length === 0 || Date.now() >= deadline) return;
  const until = performance.now() + Math.max(0, deadline - Date.now());
  const sync = syncDaemon(tree, WAKE_POLL_MS, paths, until, "wait");
  try {
    if (sync.answered !== undefined) await keptAlive(sync.answered);
  } finally {
    sync.stop();
  }
}
