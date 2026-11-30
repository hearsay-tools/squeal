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
import { ALL_RUNNERS, type GatedRunner, type RunnerGate } from "./runner-gate.js";
import {
  buildWakeHint,
  commitWakeRunners,
  isKeyingDeferred,
  isRemoteDormant,
  isRunnerDeferred,
  RULES,
  remoteUnboundError,
  type WakeRule,
} from "./runner-wake-rules.js";
import { anyTestRelevant, type DirtyPaths, dirtyPaths } from "./wake-hint.js";

/*
 * Row 011-460 (`research/runner-wake.md`): wake state and the one private
 * wake procedure (`#wake`) shared by requests, HEAD moves, commit asks and
 * background wakes, parameterized by `RULES` flags. Row 011-461 removes
 * `pump` and the lock turns.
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
  /**
   * Review 0.1.673 B1 (spec 026 D21.4), row 011-460: requests a stack waiting
   * for a lease owes, kept as their declarations by key and replayed through `take`.
   */
  readonly leaseOwed = new Map<string, Request<unknown, unknown>>();

  constructor(
    private readonly host: WakeOpenHost,
    private readonly abortListing: () => void,
    private readonly replayOwed: (request: Request<unknown, unknown>) => Promise<unknown>,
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

  /** Row 011-460 (K9, second half): clears owed lease-wait requests on close. */
  close(): void {
    this.leaseOwed.clear();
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
   * request.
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
      this.wakeDormant(RULES.start);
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
    return this.#wake(committing, RULES["head-move"], { context, ledger }, true);
  }

  /**
   * D14.5: wakes a dormant remote and runs D1's catch-up once the turn
   * ends; asked during the start, once the start has set its context.
   * Row 011-460 (K4): one `gate.wakeRemote()` per wake, inside `#wake`,
   * started synchronously by `host.track` inside `wakeLater`.
   */
  wakeDormant(rule: WakeRule): void {
    // D28.3: a wake ends the dormant listing at once.
    this.abortListing();
    if (!rule.wakesDormant || !this.remoteDormant()) return;
    if (rule.skipWhenKeyingDeferred && this.keyingDeferred()) return;
    if (this.host.context() === null) {
      this.wakeAtStart = true;
      return;
    }
    this.wakeLater(ALL_RUNNERS, rule);
  }

  /**
   * D21.3: a stack that waited for a lease got one (`RunnerGate.remoteBound`):
   * the files a run left waiting are queued again, and the work owed since
   * runs, with no new edit.
   */
  remoteBound(): void {
    if (this.host.closed() || this.host.context() === null) return;
    if (this.owesFor(ALL_RUNNERS)) this.wakeLater(ALL_RUNNERS, RULES["lease-bind"]);
    void this.host.track(() =>
      this.#requeueForLease().then(
        () => {},
        (error: unknown) =>
          this.host.backgroundError("could not queue the files that waited for a lease", error),
      ),
    );
    // Review 0.1.673 B1: the requests owed meanwhile replay through `take`, after the catch-up.
    const owed = [...this.leaseOwed.values()];
    this.leaseOwed.clear();
    for (const request of owed) {
      void this.host.track(() =>
        this.replayOwed(request).then(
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

  /** Awaits the one wake procedure for an asker outside any lock turn. */
  wake(runners: readonly CheckRunner[], rule: WakeRule): Promise<void> {
    return this.#wake(runners, rule);
  }

  /**
   * Spec 026 D1.4: `take` once `runners` are awake. With nothing owed it is
   * taken in this turn, so a request still joins the pass queued before it
   * (row 011-198).
   */
  afterWake<T>(
    runners: readonly CheckRunner[],
    request: Request<unknown, unknown>,
    take: () => Promise<T>,
    owe?: string,
  ): Promise<T> {
    if (!this.owesFor(runners) && !this.remoteDormant()) return take();
    return this.#wake(runners, RULES.request).then(async () => {
      // Review 0.1.673 B1: a stack the wake bound to no pool takes no request over an unlisted ledger.
      await this.host.gate?.remoteSettled();
      const why = this.host.gate?.remoteUnbound() ?? null;
      if (why === null) return take();
      throw this.notTaken(why, request, owe);
    });
  }

  /**
   * Review 0.1.673 B1 (spec 026 D21.2, D21.4): records `request` under `owe`
   * when waiting for a lease and returns the `RemoteUnbound` refusal.
   */
  notTaken(why: string, request: Request<unknown, unknown>, owe: string | undefined): Error {
    const waits = this.host.gate?.waitsForLease() === true;
    if (waits && owe !== undefined) this.leaseOwed.set(owe, request);
    return remoteUnboundError(why, waits, owe);
  }

  /** Runs `#wake` tracked once the caller's lock turn ends (or after a background wake). */
  wakeLater(runners: readonly CheckRunner[], rule: WakeRule): void {
    const subject = rule.backgroundErrorSubject ?? "could not open the runner for a request";
    void this.host.track(() =>
      this.#wake(runners, rule).catch((error: unknown) =>
        this.host.backgroundError(subject, error),
      ),
    );
  }

  /**
   * Row 011-460: the one wake procedure shared by requests, HEAD moves,
   * commit asks and background wakes, whose differences are `rule` flags.
   * Review 0.1.695: its awaits are those of the paths it replaces, one for
   * one (`#wokeWaiting` and `#catchUp` stay `async` helpers), so a wake asks
   * for its lock turn no sooner and no later than before the row: a request
   * that came beside it keeps its place.
   */
  async #wake(
    runners: readonly CheckRunner[],
    rule: WakeRule,
    turn?: { readonly context: SchedulerContext; readonly ledger: Ledger },
    checkHead?: boolean,
  ): Promise<void> {
    if (turn !== undefined && checkHead === true) {
      const { head } = await turn.context.head();
      if (head === turn.ledger.revision.head) return;
    }
    if (!this.#mayWake(rule, turn === undefined)) return;
    // Spec 026 D14.5: a wake opens a dormant remote for the daemon's life.
    // D21.3: a stack that found no pool free keeps the work owed.
    const waiting = await this.#wokeWaiting();
    if (turn === undefined && (waiting || this.host.closed())) return;
    const hold = this.host.gate?.hold(runners);
    try {
      const opened = this.#owing(hold);
      if (turn !== undefined) {
        // Inside the caller's lock turn (the HEAD move): the catch-up runs in it.
        if (waiting) return;
        const listed = await this.#catchUp(turn.context, turn.ledger);
        this.#afterTurnCatchUp(listed, opened, rule);
        return;
      }
      if (!this.owesKeying() && opened.length === 0) return;
      await this.#catchUpInLock(opened);
      if (!this.#pumps(rule, hold)) return;
      // The runners stay open until the work queued for them is applied; a close ends the wait.
      await this.host.work
        .afterTier(async () => {}, "waiting for an opened runner's catch-up")
        .catch(() => {});
    } finally {
      hold?.release();
    }
  }

  /** Whether a wake goes on: outside a lock turn only once started and not closed; K3 for every asker. */
  #mayWake(rule: WakeRule, outside: boolean): boolean {
    if (outside && (this.host.closed() || this.host.context() === null)) return false;
    // K3: an asker that may not wake a dormant remote leaves it dormant.
    return rule.wakesDormant || !this.remoteDormant();
  }

  /** Of the held runners, those that owe a wake (a pure read of the gate). */
  #owing(hold: { readonly runners: readonly GatedRunner[] } | undefined): readonly GatedRunner[] {
    if (hold === undefined) return [];
    return this.host.gate?.owing(hold.runners) ?? [];
  }

  /** After a catch-up in the caller's turn: K2 skips the recheck and the pump. */
  #afterTurnCatchUp(listed: boolean, opened: readonly GatedRunner[], rule: WakeRule): void {
    if (rule.k2SkipRecheckAndWait) return;
    if (!listed && opened.length > 0) this.host.work.queueWake();
    this.host.pump();
  }

  /** The catch-up in a lock turn of the wake's own (row 011-461 hands it to the intake). */
  #catchUpInLock(opened: readonly GatedRunner[]): Promise<void> {
    return this.host.lock.run(async () => {
      if (this.host.closed() || this.host.awaitingInstall() || this.host.reinstalled()) return;
      const { context, ledger } = this.host.started();
      const listed = await this.#catchUp(context, ledger);
      if (!listed && opened.length > 0) this.host.work.queueWake();
    }, "opening the runner for a request");
  }

  /** Starts work after the catch-up; true when held runners wait for the applied work. */
  #pumps(rule: WakeRule, hold: { readonly runners: readonly GatedRunner[] } | undefined): boolean {
    if (rule.k2SkipRecheckAndWait) return false;
    this.host.pump();
    return hold !== undefined && hold.runners.length > 0;
  }

  /**
   * Spec 026 D21.3 (row 026-54): wakes the remote; true when it is a stack
   * whose walk bound no pool, so the work stays owed. Only the walk is
   * awaited (its claims and connects), never a lease.
   */
  async #wokeWaiting(): Promise<boolean> {
    // D28.3: a wake ends the dormant listing at once.
    this.abortListing();
    await this.host.gate?.wakeRemote();
    if (this.host.gate?.waitsForLease() === true) return this.remoteDormant();
    return (this.host.gate?.remoteUnbound() ?? null) !== null;
  }

  /**
   * The wake's work, under a lock turn: the owed baseline, or the owed
   * runner work queued. True: the baseline ran, which listed every open runner.
   */
  async #catchUp(context: SchedulerContext, ledger: Ledger): Promise<boolean> {
    if (!this.baselineOwed) {
      this.host.work.catchUp();
      return false;
    }
    this.baselineOwed = false;
    const changed = this.host.work.forgetOwed();
    await this.runBaseline(context, ledger, changed);
    return true;
  }
}
