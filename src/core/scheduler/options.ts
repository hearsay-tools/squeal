import type { PoolCapacity } from "../capacity/pool.js";
import type { Hasher } from "../hash/hasher.js";
import type { HostLoad } from "../retry/load.js";
import type { HeadState } from "../revision/reconcile.js";
import type { BusyWaits } from "../store/busy.js";
import type { GroupSlotScope } from "../types/capacity.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { DormantListingCall } from "../types/dormant-listing.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import type { FileChange } from "../types/revision.js";
import type { RunnerAdapter } from "../types/runner.js";
import type { StateSink } from "../types/state.js";
import type { Store } from "../types/store.js";
import type { FeedPasses } from "../types/watcher.js";
import type { Clock } from "./clock.js";
import type { FailureDescriber } from "./records.js";
import type { RunnerGate } from "./runner-gate.js";

export interface SchedulerOptions {
  /** Worktree root. Must be its realpath, like the runner's. */
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly store: Store;
  readonly runner: RunnerAdapter;
  /**
   * Spec 026 D1 (review 0.1.616 B1): the gate `runner`'s members key through,
   * which an explicit request holds open for the deferred runners it needs.
   * Absent: no member is gated, and deferral is the scheduler's alone.
   */
  readonly runnerGate?: RunnerGate;
  /**
   * Spec 026 D28.1: the local listing of a dormant worktree, called after
   * the start with no lock held. Absent: a dormant start lists nothing
   * (`listWhenDormant: false`, D25.2, or no remote).
   */
  readonly dormantListing?: DormantListingCall;
  /** Known state and transitions (task 001-21). */
  readonly sink: StateSink;
  readonly policy: Policy;
  readonly squealVersion: string;
  /** `StorePaths.runsDir`; each run logs to `<runsDir>/<run-id>` (D1). */
  readonly runsDir: AbsolutePath;
  /** `HEAD` and the dirty flag for new revisions. */
  readonly head: () => Promise<HeadState>;
  /** Summary and fingerprint of a failure. Defaults to `describeFailure` (D6). */
  readonly describeFailure?: FailureDescriber;
  /**
   * The most new failures of one tier that are re-run (task 001-171): with
   * more, none is, and a note says why. Defaults to `RERUN_CAP`.
   */
  readonly rerunCap?: number;
  /**
   * The host's one-minute load and CPU count, read when a `load` retry may
   * run and when a tier starts (001-368). Defaults to `hostLoad`.
   */
  readonly hostLoad?: () => HostLoad;
  /**
   * The longest one runner-part call is awaited before it is abandoned (task
   * 001-228). Defaults to `runnerPartBoundMs` of policy `runner.timeoutMs`.
   */
  readonly runnerPartMs?: number;
  /**
   * The daemon's incarnation (`daemonIncarnation`), which each commit names
   * as the writer of the store's re-key moves (task 001-268). Absent: none,
   * and no wait trusts the moves.
   */
  readonly incarnation?: string;
  /**
   * The incarnation of the daemon registered on the worktree before this
   * one (`predecessorIncarnation`), `null` when none ever was. The first
   * commit takes in what it left unless it wrote the record's moves last
   * (`adoptsAtFirstCommit`). Absent: not known, and the first commit does.
   */
  readonly predecessor?: string | null;
  /**
   * The start resumes a rest (spec 011 C9 as amended 2026-10-21, row
   * 011-91): the daemon before it stopped unused and no heartbeat came
   * after. Whatever `baseline.onStart`, the baseline queues what the start
   * revision and each unrefined revision reached, a file hashed for the
   * first time counting as added by the start revision. Absent: no rest.
   */
  readonly resumesRest?: boolean;
  /**
   * The full extra-file list whenever it grows. Called while a batch is being
   * handled: hand it to `ChangeFeed.setExtraFiles` without awaiting, because
   * the feed delivers the next batch only after this one.
   */
  readonly onExtraFiles?: (paths: readonly RelativePath[]) => void;
  /**
   * Row 011-198: the change feed's passes. `requestFullSuite` notes how many started, awaits a
   * pass outside the lock, and plans only when one that started after the note was delivered;
   * otherwise it rejects and records no checkpoint. A lagging feed delays the checkpoint, and a
   * failed or closed one gives none: neither plans it at a revision older than the worktree.
   * Absent: no pass first.
   */
  readonly passes?: FeedPasses;
  /**
   * Called with the changes of every new revision, inside the transaction
   * that stores it. Returns the policy to apply from this revision on, or
   * `null` to keep the current one; the daemon reloads when the changes
   * include `squeal.config.json` (spec 001 D11, review S3). A new `inputs`
   * re-selects the declared inputs and re-assembles every closure; a new
   * `env.allowlist` moves every environment hash and reads the environments
   * again, the same paths a content or config change takes. `runner.*` keys
   * apply from the next tier; `baseline.onStart` only at the next start.
   */
  readonly reloadPolicy?: (changes: readonly FileChange[]) => Policy | null;
  /**
   * Row 018-79: test files whose assembled closure list changed, as the
   * key index takes it, so the shared reader re-keys an import of them over
   * the new list. Called inside keying: the callee only takes note.
   */
  readonly onListsChanged?: (testFiles: readonly TestFileRef[]) => void;
  /**
   * Errors of background work: tiers, the runner part of a revision,
   * persisting notes. Errors storing a revision reject `handleBatch`.
   */
  readonly onError?: (error: Error) => void;
  /**
   * Row 015-130: once a tier's record committed, at most once per run, the
   * key each of its files' results were stored under, by `testFileId`;
   * `null`, none (re-run, discarded, superseded, a focused tier). A throw
   * goes to `onError`. Absent: none told.
   */
  readonly onRunRecorded?: (
    runId: string,
    storedKeys: ReadonlyMap<string, CheckKey | null>,
  ) => void;
  /**
   * The daemon's log (row 011-309): a lane's wait for the pool writes one
   * line when it starts and one, with its seconds, when it is granted.
   * Absent: none.
   */
  readonly log?: (line: string) => void;
  /**
   * Task 001-422: the busy wait of each write the pump awaits, below the
   * store's own (`BUSY_SLICE_MS` in the daemon), only with `busyWaits`,
   * whose give-up resumes the pump (row 011-132 slice 4). Absent, or
   * without `busyWaits`: the store's.
   */
  readonly busySliceMs?: number;
  /**
   * Task 001-422: where the pump reports a write that gave up on a busy
   * store, and its resume. With it, such an error is no stall and no note:
   * the pump resumes after `busyBackoffMs`.
   */
  readonly busyWaits?: BusyWaits;
  /**
   * The install went under the running scheduler (a reinstall, task
   * 001-113): it stores nothing more. Or the daemon's own runtime went
   * (`runtimeDir`, row 011-106): it starts no tier. Persist `note` and close;
   * the next daemon starts fresh. Without it the scheduler persists the note
   * itself.
   */
  readonly onReinstall?: (note: string) => void;
  /**
   * The daemon's own module directory (row 011-106): before each tier and
   * when a tier ends the scheduler checks it is there. Once it is gone, no
   * tier starts, the files stay queued for the next daemon, a tier that ran
   * meanwhile is queued again once per key, and `onReinstall` gets
   * `runtimeGoneNote`. Absent: never checked.
   */
  readonly runtimeDir?: AbsolutePath;
  /**
   * The daemon's stop began (its phase is `stopping`), which it sets before
   * the scheduler's close: no tier starts, and a tier that crashes then is an
   * interrupted run, queued again once per key (row 011-66). Without it, the
   * scheduler's own close.
   */
  readonly stopping?: () => boolean;
  readonly hasher?: Hasher;
  /** Allow-listed variables for the environment hash. Defaults to `process.env`. */
  readonly env?: NodeJS.ProcessEnv;
  /** Row 011-351: the one clock every scheduler module reads; default `hostClock()`. */
  readonly clock?: Clock;
  /** How the slow tier waits (spec 004 D2, D3); defaults suit a daemon. */
  readonly slow?: SlowTierOptions;
  /**
   * The per-user pool of test processes (spec 001 D11 Capacity, task
   * 001-376): backlog and checkpoint tiers take a grant from it, an edit's
   * tier never does. Absent: no pool, and no tier carries a grant.
   */
  readonly capacity?: CapacityOptions;
}

/** Where the pool is and how large; the numbers come from the user's config (task 001-377). */
export interface CapacityOptions extends PoolCapacity {
  /** The pool's directory: the slow slot's, `slowSlotDir()` (spec 004 D2). */
  readonly dir: AbsolutePath;
  /** How often a daemon running a backlog tier refreshes its mark; default `MARK_REFRESH_MS`. */
  readonly refreshMs?: number;
}

/** The slow tier's surroundings, for tests and the daemon. */
export interface SlowTierOptions {
  /** Directory of the per-user slot (`slow.lock`). Default `slowSlotDir()` (spec 004 D2). */
  readonly slotDir?: AbsolutePath;
  /**
   * Where a group's `maxParallel` counts (spec 019 D3, `capacity.groupSlotScope`)
   * and the repository's Git common dir, which names its directory in
   * `slotDir` under `"repository"` (`slotFiles`). The daemon passes the host
   * config's, default `"repository"`. Absent: `"user"`, the files in
   * `slotDir` itself, as before groups.
   */
  readonly slotScope?: SlotScope;
  /**
   * How often pending slow work that cannot start is looked at again: the
   * slot taken, a consumer in a turn. Also the load guard's recheck (D3).
   * Default and maximum 15000.
   */
  readonly recheckMs?: number;
  /** The load guard's readings (`CapacityWait.load`, `cpus`); default the host's. */
  readonly load?: () => readonly number[];
  readonly cpus?: () => number;
  /**
   * How long a slow lane's runner instance stays open while its slow files
   * wait and none starts (row 011-211). Default `SLOW_RELEASE_MS`, 60000.
   */
  readonly releaseMs?: number;
}

/** A group slot's scope and the repository it is for (`SlowTierOptions.slotScope`). */
export interface SlotScope {
  readonly scope: GroupSlotScope;
  readonly commonDir: AbsolutePath;
}
