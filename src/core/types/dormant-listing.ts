import type { TestFileRef } from "./keys.js";
import type { RunnerEnvironment } from "./runner.js";

/**
 * Spec 026 D27: what the local listing of a dormant worktree answered. The
 * environments are the ones to key with: under `"remote-key"` each already
 * carries the lane's last verified remote machine (D28.2).
 */
export interface DormantListing {
  /** `environment()` of the dedicated local adapters, in the composite's order. */
  readonly environments: readonly RunnerEnvironment[];
  /** `testFiles()` of the dedicated local adapters. */
  readonly testFiles: readonly TestFileRef[];
  /** `traits.omittedTestFiles()` summed over the adapters. */
  readonly omitted: number;
}

/**
 * Spec 026 D27: the daemon's dormant listing call. It starts no host when
 * the policy is not eligible (D27.2) or, under `"remote-key"`, no machine is
 * recorded (D26.3). `null`: no listing, for any reason; the reason is in the
 * daemon's log only (D27.5). `signal` aborts the wait and the calls at once.
 */
export type DormantListingCall = (signal: AbortSignal) => Promise<DormantListing | null>;
