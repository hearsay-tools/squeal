import { listingDone } from "../core/daemon/at-asks.js";
import {
  leaseWaitOf,
  leaseWaitUnlisted,
  readRemoteSummary,
  remoteDormant,
} from "../core/status/remote-status.js";
import type { WorktreeId } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import { listingOutage, outageText } from "./remote-outage-text.js";

/*
 * Row 023-94 (issue #329; spec 023 D7.3, D7.6, spec 026 D14.6, D21.4): a
 * commit daemon whose listing never completed (its remote is dormant, or a
 * stack waits for a lease, or the remote was refused or lost) lists no
 * test file; that is no listing that excludes a file. Its reason is read
 * from what the daemon stored, with the texts plain `squeal status` uses,
 * and ends with the retry, which is the call itself: `squeal proof`,
 * `status --at --run` and `status --at --wait` wake the daemon again
 * (`commit-wake`, `wakeCommit`). `no runner lists it` stays for a completed listing.
 */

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
 * Why a commit daemon whose listing never completed lists nothing, ending
 * with `retry`: that it could not open its runners (`openFailed`, as it
 * told, review 0.1.675 S1), else `dormantWhy`, else the remote outage it
 * recorded (refused or lost under `whenLost: "not-run"`, `outageText`);
 * `null` once its listing completed, or with none of them.
 */
export function unlistedWhy(
  main: Store,
  id: WorktreeId,
  retry: string,
  openFailed?: string,
): string | null {
  if (openFailed !== undefined && !listingDone(main, id))
    return `${OPEN_FAILED}: ${openFailed}; ${retry}`;
  const dormant = dormantWhy(main, id, retry);
  if (dormant !== null || listingDone(main, id)) return dormant;
  const outage = listingOutage(main, id, main.testFileKeys.list(id));
  if (outage === null) return null;
  // Review 0.1.676 B3: a force command names the commit daemon's worktree, not the caller's.
  return `tests not listed: ${outageText(outage, "squeal", main.worktrees.get(id)?.root)}; ${retry}`;
}

/** Review 0.1.675 S1: what a commit daemon that could not open its runners reads, before why. */
export const OPEN_FAILED = "could not open its runners";

/** The retry of a proof: the call itself, which wakes the commit daemon again. */
export const PROOF_RETRY = "run the same squeal proof again to wake it";

/** The retry of `status --at --run`: the call itself, which wakes the commit daemon again. */
export const RUN_RETRY = "run the same squeal status --at --run again to wake it";
