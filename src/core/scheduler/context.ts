import type { Hasher } from "../hash/hasher.js";
import { notRunOf } from "../not-run.js";
import type { HostLoad } from "../retry/load.js";
import type { HeadState } from "../revision/reconcile.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import type { Policy } from "../types/policy.js";
import type { FileChange } from "../types/revision.js";
import type { RunnerAdapter } from "../types/runner.js";
import type { StateSink } from "../types/state.js";
import type { Store } from "../types/store.js";
import type { CalendarSteps } from "./calendar-steps.js";
import type { TierCapacity } from "./capacity.js";
import type { WorktreeKeys } from "./keying.js";
import type { BacklogQuiet } from "./quiet.js";
import type { FailureDescriber } from "./records.js";
import type { Wakes } from "./wakes.js";

/** What every part of the scheduler reads. One per worktree. */
export interface SchedulerContext {
  /** Worktree root, realpath. */
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly store: Store;
  readonly runner: RunnerAdapter;
  readonly sink: StateSink;
  /** Replaced when a revision reloads it (`reloadPolicy`). */
  policy: Policy;
  /** `SchedulerOptions.reloadPolicy`; `null` keeps the policy. */
  readonly reloadPolicy: (changes: readonly FileChange[]) => Policy | null;
  readonly keys: WorktreeKeys;
  readonly hasher: Hasher;
  /** `<store>/runs`; each run logs to `<runsDir>/<run-id>` (D1). */
  readonly runsDir: AbsolutePath;
  readonly describe: FailureDescriber;
  readonly head: () => Promise<HeadState>;
  readonly now: () => EpochMs;
  /** Records a factual note for status, for errors the scheduler worked around. */
  readonly note: (message: string, notRun?: NotRunReason | null) => void;
  /** `SchedulerOptions.rerunCap`. */
  readonly rerunCap: number;
  /** `SchedulerOptions.hostLoad`; absent, `hostLoad`. */
  readonly hostLoad?: () => HostLoad;
  /** `SchedulerOptions.runnerPartMs`; absent, `runnerPartBoundMs` of the policy's run timeout. */
  readonly runnerPartMs?: number;
  /** `SchedulerOptions.incarnation`. */
  readonly incarnation?: string;
  /** `SchedulerOptions.predecessor`; absent, not known. */
  readonly predecessor?: string | null;
  /** The per-user pool backlog and checkpoint tiers take permits from (`SchedulerOptions.capacity`). */
  readonly capacity?: TierCapacity;
  /** The lanes that wait for quiet after a backlog tier's cancel (C4 step 5, row 011-82); absent, none waits. */
  readonly quiet?: BacklogQuiet;
  /** The scheduler's wake loop (row 011-352): a runner-part call's bound arms through it. */
  readonly wakes: Wakes;
  /**
   * Row 011-377: the calendar steps the scheduler's clock saw; a stored
   * stamp a wait compares counts from when this daemon first saw it
   * (`CalendarSteps.local`). Absent, a clock with no step.
   */
  readonly steps?: CalendarSteps;
  /**
   * Row 018-86 (spec 018 D14 as amended 2026-12-07): runs `work`, holding
   * the list changes keying tells meanwhile, and tells them once when the
   * outermost work ends, each file once, also when it throws. Absent, each
   * change is told at once.
   */
  readonly batchListChanges?: <T>(work: () => Promise<T>) => Promise<T>;
}

/** Paths that changed at no revision: for baseline and `run --all` ordering. */
export const NOTHING_CHANGED: ReadonlySet<RelativePath> = new Set();

/**
 * Calls the runner and turns a rejection into a note and `null`. `subject`
 * names the call with its test file or paths (review N2); the note, which
 * `onFailure` also receives, is the reason a failed call gives its files.
 *
 * Spec 001 D5: "A runner call that fails is a state, never a skip". Callers
 * decide what the failure means for which files.
 */
export async function tryRunner<T>(
  context: Pick<SchedulerContext, "note">,
  subject: string,
  call: () => Promise<T>,
  onFailure?: (reason: string, notRun: NotRunReason | null) => void,
): Promise<T | null> {
  try {
    return await call();
  } catch (error) {
    const reason = `runner ${subject} failed: ${error instanceof Error ? error.message : String(error)}`;
    const notRun = notRunOf(error);
    context.note(reason, notRun);
    onFailure?.(reason, notRun);
    return null;
  }
}
