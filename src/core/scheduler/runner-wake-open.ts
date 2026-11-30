import { healsOnLease } from "../not-run.js";
import type { CheckRunner } from "../types/check-groups.js";
import type { RelativePath } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import type { Policy } from "../types/policy.js";
import { deferredStart } from "./bootstrap.js";
import type { SchedulerContext } from "./context.js";
import { stopWaiting } from "./install.js";
import type { Ledger } from "./ledger.js";
import type { Mutex } from "./mutex.js";
import { storeOwesAtStart } from "./owed-at-start.js";
import type { NowRequest, Request } from "./request-intake-types.js";
import { ALL_RUNNERS, type RunnerGate } from "./runner-gate.js";
import {
  buildWakeHint,
  commitWakeRunners,
  isKeyingDeferred,
  isRemoteDormant,
  isRunnerDeferred,
  remoteUnboundError,
} from "./runner-wake-rules.js";
import { anyTestRelevant, type DirtyPaths, dirtyPaths } from "./wake-hint.js";

/*
 * Row 011-459: wake state and opening procedures moved as they are out of
 * `TierScheduler` (`#start`, `#owedAtStart`, `#wakeDormant`, `#wokeWaiting`,
 * `#remoteBound`, `#owesKeying`, `#wakeKeying`, `#catchUp`, `#owesFor`,
 * `#afterWake`, `#notTaken`, `#wakeLater`, and the HEAD-move branch).
 * Row 011-460 unifies the three wake paths; row 011-461 removes `pump` and
 * the lock turns.
 */

/** The five `RunnerWork` members the wake module calls. */
export interface WakeRunnerWork {
  owes(): boolean;
  catchUp(): void;
  forgetOwed(): ReadonlySet<RelativePath>;
  queueWake(): void;
  afterTier<T>(task: () => Promise<T>, operation: string): Promise<T>;
}

/** The intake entry point `RunnerWake` wraps. */
export interface WakeIntake {
  take<A>(request: NowRequest<A>): A;
  take<A, P>(request: Request<A, P>): Promise<A>;
}

/** What `RunnerWakeOpen` needs from the scheduler. */
export interface WakeOpenHost {
  readonly lock: Mutex;
  readonly gate: RunnerGate | undefined;
  readonly work: WakeRunnerWork;
  readonly intake: WakeIntake;
  started(): { context: SchedulerContext; ledger: Ledger };
  context(): SchedulerContext | null;
  ledger(): Ledger | null;
  closed(): boolean;
  awaitingInstall(): boolean;
  reinstalled(): boolean;
  policy(): Policy;
  /** The scheduler's baseline; `ran` is called right after it ends, inside the same call. */
  baseline(
    context: SchedulerContext,
    ledger: Ledger,
    extraChanges: ReadonlySet<RelativePath> | undefined,
    ran: () => void,
  ): Promise<void>;
  recovery(match: (reason: NotRunReason) => boolean): Request<number>;
  track<T>(work: () => Promise<T>): Promise<T>;
  backgroundError(subject: string, error: unknown): void;
  dirtyPaths?: () => Promise<DirtyPaths | null>;
  pump(): void;
}

export class RunnerWakeOpen {
  /** Spec 026 D1: the start keyed nothing (`deferredStart`); the first explicit request runs the baseline. */
  baselineOwed = false;
  /** Spec 026 D14.3: work owed at start wakes the dormant remote once the start ends. */
  wakeAtStart = false;
  /**
   * Spec 026 D14.4, D28.5: a dormant listing was applied and no baseline ran
   * since, so its closures from the store are unproven (`buildWakeHint`).
   */
  listedUnproven = false;
  /** Review 0.1.673 B1 (spec 026 D21.4): requests a stack waiting for a lease owes, by kind. */
  readonly leaseOwed = new Map<string, () => Promise<unknown>>();

  constructor(
    private readonly host: WakeOpenHost,
    private readonly abortListing: () => void,
  ) {}

  keyingDeferred(): boolean {
    return isKeyingDeferred(this.host.policy());
  }

  remoteDormant(): boolean {
    return isRemoteDormant(this.host.gate);
  }

  runnerDeferred(): boolean {
    return isRunnerDeferred(this.host.policy(), this.host.gate);
  }

  /** Spec 026 D1.2: the start's baseline or runner work is owed to the next wake. */
  owesKeying(): boolean {
    return this.baselineOwed || this.host.work.owes();
  }

  /** Spec 026 D1.4: whether a request for `runners` owes a wake first. */
  owesFor(runners: readonly CheckRunner[]): boolean {
    return this.owesKeying() || (this.host.gate?.owing(runners).length ?? 0) > 0;
  }

  /** Runs the scheduler's baseline and clears unproven listing and gate debt. */
  runBaseline(
    context: SchedulerContext,
    ledger: Ledger,
    extraChanges?: ReadonlySet<RelativePath>,
  ): Promise<void> {
    // Review 0.1.692 S2: in the baseline's own call, as before the move, with no turn between.
    return this.host.baseline(context, ledger, extraChanges, () => {
      this.listedUnproven = false;
      // Review 0.1.616 B1: what an open runner missed before is listed afresh now.
      this.host.gate?.keyed(ALL_RUNNERS);
    });
  }

  /**
   * Spec 026 D1.2: the start's keying, at start or at the install that
   * ends a wait: the baseline, or, while the runner keying is deferred, a
   * start with no runner call that owes the baseline to the first explicit
   * request (`wakeKeying`).
   */
  async startInTurn(context: SchedulerContext, ledger: Ledger): Promise<void> {
    // Spec 026 D21.3: an eager stack's walk ends first; one that found no pool free defers the start.
    // Row 026-71: under any `whenFull`, since a `"not-run"` stack is not dormant while it walks.
    await this.host.gate?.remoteSettled();
    if (!this.runnerDeferred()) return this.runBaseline(context, ledger);
    // Spec 026 D14.3: read before `deferredStart` commits the rows with no key.
    const stored =
      this.remoteDormant() &&
      !this.keyingDeferred() &&
      storeOwesAtStart(context.store, context.worktreeId);
    stopWaiting(context);
    deferredStart(context, ledger);
    this.baselineOwed = true;
    // Spec 026 D14.3: work owed at start wakes a dormant remote at once.
    if (this.remoteDormant() && (stored || (await this.owedAtStart(context, ledger)))) {
      this.wakeDormant();
    }
  }

  /**
   * D14.3: work owed at start beside the store's (`storeOwesAtStart`, read
   * before the rows lose their keys): a test-relevant path dirty against
   * `HEAD`.
   */
  async owedAtStart(context: SchedulerContext, ledger: Ledger): Promise<boolean> {
    if (this.keyingDeferred()) return false;
    const dirty = this.host.dirtyPaths
      ? await this.host.dirtyPaths()
      : await dirtyPaths(context.root);
    if (dirty === null) return true;
    return anyTestRelevant(
      dirty.paths,
      buildWakeHint(context, ledger, this.listedUnproven),
      dirty.added,
    );
  }

  /**
   * Spec 026 D1.4, D14.5: HEAD-move catch-up inside `#pass` before
   * reconciling a batch when a `commit` group is configured and baseline is owed.
   */
  headMoveInTurn(context: SchedulerContext, ledger: Ledger): Promise<void> | null {
    const committing = commitWakeRunners(context.policy);
    // Nothing awaited when no commit group owes a baseline, as before the move (review 0.1.692 S2).
    if (!this.baselineOwed || committing.length === 0) return null;
    return this.#headMove(context, ledger, committing);
  }

  async #headMove(
    context: SchedulerContext,
    ledger: Ledger,
    committing: readonly CheckRunner[],
  ): Promise<void> {
    const { head } = await context.head();
    if (head === ledger.revision.head) return;
    // Spec 026 D14.5: a `commit` group's trigger on a HEAD move wakes a dormant remote.
    // D21.3: a stack that found no pool free keeps the work owed.
    const waiting = await this.wokeWaiting();
    const hold = this.host.gate?.hold(committing);
    try {
      if (!waiting) await this.catchUp(context, ledger);
    } finally {
      hold?.release();
    }
  }

  /**
   * D14.5: wakes a dormant remote and runs D1's catch-up once the turn
   * ends; asked during the start, once the start has set its context.
   */
  wakeDormant(): void {
    // D28.3: a wake ends the dormant listing at once.
    this.abortListing();
    if (!this.remoteDormant() || this.keyingDeferred()) return;
    if (this.host.context() === null) {
      this.wakeAtStart = true;
      return;
    }
    // D21.3: a stack that may wait for a lease walks once, in `wakeKeying`.
    const gate = this.host.gate;
    if (gate !== undefined && !gate.waitsForLease()) {
      void this.host.track(() => gate.wakeRemote());
    }
    this.wakeLater(ALL_RUNNERS);
  }

  /**
   * Spec 026 D21.3 (row 026-54): wakes the remote; true when it is a stack
   * whose walk bound no pool, so the work stays owed.
   */
  async wokeWaiting(): Promise<boolean> {
    this.abortListing();
    await this.host.gate?.wakeRemote();
    if (this.host.gate?.waitsForLease() === true) return this.remoteDormant();
    return (this.host.gate?.remoteUnbound() ?? null) !== null;
  }

  /**
   * D21.3: a stack that waited for a lease got one (`RunnerGate.remoteBound`):
   * the files a run left waiting are queued again, and the work owed since
   * runs, with no new edit.
   */
  remoteBound(): void {
    if (this.host.closed() || this.host.context() === null) return;
    if (this.owesFor(ALL_RUNNERS)) this.wakeLater(ALL_RUNNERS);
    void this.host.track(() =>
      this.#requeueForLease().then(
        () => {},
        (error: unknown) =>
          this.host.backgroundError("could not queue the files that waited for a lease", error),
      ),
    );
    // Review 0.1.673 B1: the requests owed meanwhile run now, after the catch-up.
    const owed = [...this.leaseOwed.values()];
    this.leaseOwed.clear();
    for (const take of owed) {
      void this.host.track(() =>
        this.afterWake(ALL_RUNNERS, take).then(
          () => {},
          (error: unknown) =>
            this.host.backgroundError("could not run a request that waited for a lease", error),
        ),
      );
    }
  }

  #requeueForLease(): Promise<number> {
    if (this.host.closed() || this.host.context() === null || this.host.ledger() === null) {
      return Promise.resolve(0);
    }
    return this.host.intake.take(this.host.recovery(healsOnLease));
  }

  /**
   * Spec 026 D1.4: an explicit request opens `runners`. A start that keyed
   * nothing runs its baseline now, with the paths changed since as edits;
   * otherwise the runner work owed since the last wake is queued, so the
   * request waits for it.
   */
  async wakeKeying(runners: readonly CheckRunner[]): Promise<void> {
    if (this.host.closed() || this.host.context() === null) return;
    // Spec 026 D14.5: an explicit request wakes a dormant remote for the daemon's life.
    // D21.3: a stack that found no pool free keeps the work owed; the request answers now.
    if ((await this.wokeWaiting()) || this.host.closed()) return;
    const hold = this.host.gate?.hold(runners);
    try {
      const opened = this.host.gate?.owing(hold?.runners ?? []) ?? [];
      if (!this.owesKeying() && opened.length === 0) return;
      await this.host.lock.run(async () => {
        if (this.host.closed() || this.host.awaitingInstall() || this.host.reinstalled()) return;
        const { context, ledger } = this.host.started();
        const listed = await this.catchUp(context, ledger);
        if (!listed && opened.length > 0) this.host.work.queueWake();
      }, "opening the runner for a request");
      this.host.pump();
      if ((hold?.runners.length ?? 0) === 0) return;
      // The runners stay open until the work queued for them is applied; a close ends the wait.
      await this.host.work
        .afterTier(async () => {}, "waiting for an opened runner's catch-up")
        .catch(() => {});
    } finally {
      hold?.release();
    }
  }

  /**
   * `wakeKeying`'s work, under the lock: the owed baseline, or the owed
   * runner work queued. True: the baseline ran, which listed every open runner.
   */
  async catchUp(context: SchedulerContext, ledger: Ledger): Promise<boolean> {
    if (!this.baselineOwed) {
      this.host.work.catchUp();
      return false;
    }
    this.baselineOwed = false;
    const changed = this.host.work.forgetOwed();
    await this.runBaseline(context, ledger, changed);
    return true;
  }

  /**
   * Spec 026 D1.4: `take` once `runners` are awake. With nothing owed it is
   * taken in this turn, so a request still joins the pass queued before it
   * (row 011-198).
   */
  afterWake<T>(runners: readonly CheckRunner[], take: () => Promise<T>, owe?: string): Promise<T> {
    if (!this.owesFor(runners) && !this.remoteDormant()) return take();
    return this.wakeKeying(runners).then(async () => {
      // Review 0.1.673 B1: a stack the wake bound to no pool takes no request over an unlisted ledger.
      await this.host.gate?.remoteSettled();
      const why = this.host.gate?.remoteUnbound() ?? null;
      if (why === null) return take();
      throw this.notTaken(why, take, owe);
    });
  }

  /**
   * Review 0.1.673 B1 (spec 026 D21.2, D21.4): records `take` under `owe`
   * when waiting for a lease and returns the `RemoteUnbound` refusal.
   */
  notTaken(why: string, take: () => Promise<unknown>, owe: string | undefined): Error {
    const waits = this.host.gate?.waitsForLease() === true;
    if (waits && owe !== undefined) this.leaseOwed.set(owe, take);
    return remoteUnboundError(why, waits, owe);
  }

  /** `wakeKeying` from inside a lock turn: it runs once the turn ends. */
  wakeLater(runners: readonly CheckRunner[]): void {
    void this.host.track(() =>
      this.wakeKeying(runners).catch((error: unknown) =>
        this.host.backgroundError("could not open the runner for a request", error),
      ),
    );
  }
}
