import { readInstallWait } from "../scheduler/install-wait.js";
import { covers, readRefined } from "../scheduler/refined.js";
import { leaseWaitOf, readRemoteFacts, remoteDormant } from "../status/remote-status.js";
import type { RevisionNumber, WorktreeId } from "../types/common.js";
import type { StatusHeader } from "../types/status.js";
import type { Store } from "../types/store.js";
import type { CheckpointRecord, TestFileKeyRecord } from "../types/store-records.js";

/**
 * Row 025-47: whether the worktree's test files are listed at its revision,
 * as the status header says it (`readHeader`), without its states. The
 * header and `readListing` derive these from the same reads by the same
 * rule (`listedFacts`, `dormantField`), so the two cannot disagree.
 */
export interface ListingFacts
  extends Pick<StatusHeader, "remoteState" | "remoteLeaseWait">,
    ListedFacts {}

/** The listing facts made from the revision, the refined revision and the checkpoints. */
export interface ListedFacts {
  readonly revision: RevisionNumber;
  readonly refinedRevision: RevisionNumber | null;
  /** The current revision is ahead of the refined one the daemon recorded (review wave 4.5, S1). */
  readonly runnerPartPending: boolean;
  /** A key row, or a completed full checkpoint while no install is awaited (review wave 11, B1). */
  readonly testFilesListed: boolean;
}

/** What `listedFacts` reads them from, each read as the header reads it. */
export interface ListedReads {
  readonly revision: RevisionNumber;
  readonly refinedRevision: RevisionNumber | null;
  /** An install is awaited (`readInstallWait`): nothing was listed at the current revision. */
  readonly awaiting: boolean;
  /** The last completed full checkpoint (`checkpoints.lastCompletedFull`). */
  readonly last: CheckpointRecord | null;
  /** The worktree has a key row. */
  readonly keyed: boolean;
}

/** The one rule for `runnerPartPending` and `testFilesListed`, shared by the header and `readListing`. */
export function listedFacts({
  revision,
  refinedRevision,
  awaiting,
  last,
  keyed,
}: ListedReads): ListedFacts {
  return {
    revision,
    refinedRevision,
    runnerPartPending: !covers(refinedRevision, revision),
    testFilesListed: keyed || (!awaiting && last !== null),
  };
}

/**
 * Row 025-47 (findings `research/status-wait-cpu.md`, option B): the
 * listing facts of `worktreeId` with `keys` its key rows, read as the
 * header reads them and in its order (the revision, the refined revision,
 * the install wait, the last full checkpoint, the remote summary), and
 * nothing else: no known state, which a whole header counts.
 */
export function readListing(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
): ListingFacts {
  const revision = store.revisions.latest(worktreeId)?.number ?? 0;
  const refinedRevision = readRefined(store, worktreeId);
  const awaiting = readInstallWait(store, worktreeId) !== null;
  const last = store.checkpoints.lastCompletedFull(worktreeId);
  const listed = listedFacts({ revision, refinedRevision, awaiting, last, keyed: keys.length > 0 });
  return { ...listed, ...dormantField(store, worktreeId) };
}

/**
 * Spec 026 D14.6: `remoteState` while the remote summary says it is dormant;
 * D21.4: the pools it waits on for a lease, from the same read.
 */
export function dormantField(
  store: Store,
  worktreeId: WorktreeId,
): Pick<StatusHeader, "remoteState" | "remoteLeaseWait"> {
  const facts = readRemoteFacts(store, worktreeId);
  if (!remoteDormant(facts)) return {};
  const wait = leaseWaitOf(facts);
  return { remoteState: "dormant", ...(wait === null ? {} : { remoteLeaseWait: wait }) };
}
