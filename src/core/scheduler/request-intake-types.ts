import type { RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";
import type { FileState } from "./files.js";
import type { Ledger } from "./ledger.js";

/*
 * Row 011-322: a request as the intake takes it (`RequestIntake.take`). One
 * field per shared rule, in the intake's order; each says what this request
 * does under that rule, or names why it skips it (`Skip`). Leaving out the
 * install-wait answer or the covered files does not compile: a stage returns
 * `Staged`, and a request that writes no store names what it covers.
 */

/** A rule a request does not take, and why: a reviewer searches for `skip:`. */
export interface Skip {
  readonly skip: string;
}

/**
 * What a stage decided: the answer, and the covered files. Row 011-325:
 * they are recorded in the stage's transaction under the request's id
 * (`recordCovered`), each queued, current or not queued with the reason;
 * after the commit, those queued or running are its progress record.
 */
export interface Staged<A> {
  readonly answer: A;
  /** The files it queued, found queued or running, found current, or did not queue, for itself. */
  readonly covered: readonly FileState[];
}

/** Row 011-325: the id the intake records a request's covered files under, for its answer. */
export type RequestId = string;

/** Rule 1: the start or closed answer. */
export type StartRule<A> =
  /** Answered at once, before the lock, once closed or before the start; `nothing`: it asks for nothing. */
  | { readonly closed: A; readonly nothing?: boolean }
  /**
   * Row 011-198: taken only once a pass started after it was delivered; else
   * it throws `NO_PASS`, then ", so " and what was not done for this request
   * (row 011-337): `run --all`'s "no checkpoint was planned".
   */
  | (Skip & { readonly afterPass: string })
  | Skip;

/** Rule 2: the answer while an install is awaited, or after a reinstall. */
export type InstallWaitRule<A, P> =
  /** At once, before the lock, with the closed answer. */
  | { readonly atOnce: A }
  /**
   * Under the lock, in its transaction instead of its stage; its covered
   * files are recorded not queued, with the reason, which it may answer
   * (row 011-324). `passFirst`: an awaited install's pass, which may end
   * the wait, runs before the lock.
   */
  | {
      readonly stage: (
        context: SchedulerContext,
        ledger: Ledger,
        id: RequestId,
        reason: string,
      ) => Staged<A>;
      readonly passFirst?: true;
    }
  /** Under the lock, from its plan (`always`), queuing nothing; its covered files as `stage`'s. */
  | {
      readonly answer: (
        context: SchedulerContext,
        ledger: Ledger,
        plan: P,
        reason: string,
        id: RequestId,
      ) => Staged<A>;
    }
  | Skip;

/** What `always` runner work decided: the plan its stage takes, or the answer at once. */
export type Planned<A, P> = { readonly plan: P } | { readonly answer: A };

/** What the runner said when asked again: keyed, tried again while busy, stored with the stage. */
export interface Recovery {
  key(n: number): Promise<void>;
  /**
   * Row 026-108 R1: `changedMeanwhile`, the paths a revision changed while
   * the runner was asked (`unlocked`; empty under the lock). Returns the
   * test files whose walk it did not store for that, which the next
   * refinement resolves again (`fresh-walks.ts`).
   */
  store(ledger: Ledger, changedMeanwhile: ReadonlySet<RelativePath>): readonly TestFileRef[];
}

/** Rule 3: the runner work the request waits for. */
export type RunnerWorkRule<A, P> =
  /**
   * When runner work is pending or a runner failure outstanding, the stage
   * waits for it, under the lock through every try; the runner is asked again
   * first (`null`: nothing to recover).
   */
  | {
      readonly whenPending: (context: SchedulerContext, ledger: Ledger) => Promise<Recovery | null>;
      /**
       * Row 026-108 S4: the runner is asked again in the runner work's turn
       * without the lock, as a refinement's runner phase is, so reads and
       * batches go on meanwhile; the keying and the stage take the lock.
       */
      readonly unlocked?: true;
    }
  /** Always: under the lock, behind the runner work queued before it; the plan may ask the runner. */
  | { readonly always: (context: SchedulerContext, ledger: Ledger) => Promise<Planned<A, P>> }
  | Skip;

/** Taken first, under a lock of its own, outside the store's transaction. */
export interface Outside<A> extends Skip {
  /** `null`: not this kind of request after all; the stage takes it. */
  readonly release: (context: SchedulerContext, ledger: Ledger) => { readonly answer: A } | null;
  /** What starts its work, before the pump. */
  readonly work: () => void;
}

/**
 * Rules 4 and 5: the store write, with the record of its covered files in
 * its transaction, and their progress record after the commit.
 */
export interface StageRule<A, P> {
  /** `id`: what its covered files are recorded under, for its answer (row 011-325). */
  readonly stage: (context: SchedulerContext, ledger: Ledger, plan: P, id: RequestId) => Staged<A>;
  readonly outside?: Outside<A>;
  /**
   * Row 011-325: why no covered-files record is written under its id (its
   * answer carries none, so no wait reads one); absent, one is, also for
   * its install-wait answer. Its progress record stays.
   */
  readonly record?: Skip;
}

/** No store write: under the lock once; `covers` names why it records no file. */
export interface ApplyRule<A> extends Skip {
  readonly covers: Skip;
  readonly apply: (context: SchedulerContext, ledger: Ledger) => A;
}

/** Rule 6. */
export type WakeRule =
  /** Every group's lane, before the lock: the reason. */
  | { readonly allLanes: string }
  /**
   * The group's lane, after the record; with `checkYields`, the tiers in
   * flight are checked too (row 011-397: a narrow run's batch).
   */
  | { readonly lane: string; readonly checkYields?: true }
  /**
   * The lanes of its covered files' groups, after the record: the reason.
   * A group with no lane of its own (`tests`) has none to wake.
   */
  | { readonly coveredLanes: string }
  /** The tiers in flight are checked, after its change. */
  | { readonly checkYields: true }
  | Skip;

/** The runners an asker names, resolved against the policy in force when applied. */
export type Opens = "all" | { readonly group: string } | { readonly files: readonly TestFileRef[] };

/** Before the intake, not one of its rules: the runner wake a request needs (row 011-459). */
export type RunnerWakeRule<A> =
  | {
      readonly open: Opens;
      /** D21.4: unbound under a lease wait, the request is kept under `owed` (the latest per key) and taken at the bind. */
      readonly leaseWait: { readonly owed: string } | Skip;
      /** A request taken after the wake and before this one (the retry's outage recovery); `null`: none. */
      readonly first?: (context: SchedulerContext, ledger: Ledger) => Request<unknown> | null;
      /** Row 026-61: while runner work is deferred, taken only if `onlyIf`; else it answers `else` and opens nothing. */
      readonly whileDeferred?: {
        readonly onlyIf: (context: SchedulerContext, ledger: Ledger) => boolean;
        readonly else: A;
      };
    }
  | Skip;

export interface Request<A, P = undefined> {
  /** What it does, for a lock watcher (row 011-302) and a busy wait: "taking ...". */
  readonly operation: string;
  /** Before the intake: the runner wake this request needs; the intake never reads it. */
  readonly runnerWake: RunnerWakeRule<A>;
  readonly start: StartRule<A>;
  readonly installWait: InstallWaitRule<A, P>;
  readonly runnerWork: RunnerWorkRule<A, P>;
  readonly store: StageRule<A, P> | ApplyRule<A>;
  readonly wake: WakeRule;
}

/** A request answered synchronously, with no lock and no store transaction. */
export interface NowRequest<A> {
  readonly operation: string;
  /** Before the intake: synchronous requests never wake a runner; the intake never reads it. */
  readonly runnerWake: Skip;
  readonly start: { readonly closed: A };
  readonly installWait: { readonly atOnce: A };
  readonly runnerWork: Skip;
  readonly store: Skip & {
    readonly covers: Skip;
    readonly now: (context: SchedulerContext, ledger: Ledger) => A;
  };
  readonly wake: Skip;
}
