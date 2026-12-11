import type { RelativePath } from "../types/common.js";
import type { SyncRead } from "../types/daemon.js";
import type { DormantListingCall } from "../types/dormant-listing.js";
import type { FileChange } from "../types/revision.js";
import type { SchedulerContext } from "./context.js";
import type { Ledger } from "./ledger.js";
import type { NowRequest, Request } from "./request-intake-types.js";
import { RunnerWakeListing } from "./runner-wake-listing.js";
import { RunnerWakeOpen, type WakeOpenHost } from "./runner-wake-open.js";
import {
  changesTestRelevant,
  decideNamedWake,
  decideWake,
  type NamedWakeInput,
  RULES,
  resolveOwedKey,
  type WakeDecision,
  type WakeFacts,
  type WakePayload,
  type WakeRule,
} from "./runner-wake-rules.js";

/*
 * Row 011-459 / 011-460 (spec 011 `research/runner-wake.md`; GLOSSARY "Runner wake"):
 * the one module that holds a scheduler's wake state and carries out every
 * runner wake decided by `RULES` and `decideWake`. `TierScheduler` asks it
 * through `take`, `ask` and `inTurn`.
 */

/** Askers inside the caller's lock turn. */
export type TurnAsker =
  | { readonly kind: "start" }
  | { readonly kind: "retry-taken" }
  | { readonly kind: "head-move" }
  | { readonly kind: "revision"; readonly changes: readonly FileChange[] }
  | { readonly kind: "commit-ask"; readonly group: string };

/** Askers outside any lock turn. */
export type Asker =
  | { readonly kind: "started" }
  | { readonly kind: "stop" }
  | {
      readonly kind: "named-wait";
      readonly paths: readonly RelativePath[];
      readonly read: SyncRead;
    }
  | { readonly kind: "commit-wake" };

/** The caller's lock turn: its context and ledger. */
export interface Turn {
  readonly context: SchedulerContext;
  readonly ledger: Ledger;
}

/** The scheduler ports `RunnerWake` reads and calls. */
export interface RunnerWakeHost extends WakeOpenHost {
  waitForCall<T>(call: Promise<T>): Promise<T>;
  dormantListing(): DormantListingCall | undefined;
  installStamp(): Promise<string>;
  log?(line: string): void;
}

export class RunnerWake {
  readonly #host: RunnerWakeHost;
  readonly #open: RunnerWakeOpen;
  readonly #listing: RunnerWakeListing;
  #unsubBound: (() => void) | null;

  constructor(host: RunnerWakeHost) {
    this.#host = host;
    this.#open = new RunnerWakeOpen(
      host,
      () => this.#listing.abort(),
      (req) =>
        RULES["lease-bind"].k5ReplayAllWithoutKey ? this.#takeRequest(req, true) : this.take(req),
    );
    this.#listing = new RunnerWakeListing({
      lock: host.lock,
      call: () => host.dormantListing(),
      context: () => host.context(),
      ledger: () => host.ledger(),
      closed: () => host.closed(),
      baselineOwed: () => this.#open.baselineOwed,
      awaitingInstall: () => host.awaitingInstall(),
      reinstalled: () => host.reinstalled(),
      remoteDormant: () => this.#open.remoteDormant(),
      keyingDeferred: () => this.#open.keyingDeferred(),
      track: (work) => host.track(work),
      waitForCall: (answer) => host.waitForCall(answer),
      installStamp: () => host.installStamp(),
      onListed: () => {
        this.#open.listedUnproven = true;
      },
      wakeDormant: () => this.#onListingApplied(),
      pump: () => host.pump(),
      log: (line) => host.log?.(line),
      backgroundError: (subject, error) => host.backgroundError(subject, error),
      busy: () => host.busy?.(),
    });
    // Spec 026 D21.3 (row 026-54): a stack that waited for a lease got one.
    this.#unsubBound = host.gate?.onRemoteBound(() => this.#onLeaseBind()) ?? null;
  }

  /** A request: its declared wake, then the intake. Synchronous for a `NowRequest`. */
  take<A>(request: NowRequest<A>): A;
  take<A, P>(request: Request<A, P>): Promise<A>;
  take<A, P>(request: NowRequest<A> | Request<A, P>): A | Promise<A> {
    if ("now" in request.store) return this.#host.intake.take(request as NowRequest<A>);
    return this.#takeRequest(request as Request<A, P>);
  }

  #takeRequest<A, P>(req: Request<A, P>, k5Replay = false): Promise<A> {
    const rule = req.runnerWake;
    if ("skip" in rule) return this.#host.intake.take(req);
    if (!k5Replay && rule.whileDeferred !== undefined && this.#open.runnerDeferred()) {
      const context = this.#host.context();
      const ledger = this.#host.ledger();
      if (context === null || ledger === null || !rule.whileDeferred.onlyIf(context, ledger)) {
        return Promise.resolve(rule.whileDeferred.else);
      }
    }
    const open = k5Replay ? ("all" as const) : rule.open;
    const owe = k5Replay
      ? undefined
      : "owed" in rule.leaseWait
        ? resolveOwedKey(rule.leaseWait.owed, RULES.request)
        : undefined;
    const run = this.#requestRunner(req, rule.first);
    const decision = decideWake("request", { open }, this.#facts());
    if (decision === null) return run();
    switch (decision.route) {
      case "awaited":
        return this.#open.afterWake(decision, req as Request<unknown, unknown>, run, owe);
      case "after-turn":
        this.#open.wakeLater(decision);
        return run();
      case "in-turn":
        throw new Error("request wake cannot run in-turn without a lock turn");
    }
  }

  #requestRunner<A, P>(
    req: Request<A, P>,
    first: ((context: SchedulerContext, ledger: Ledger) => Request<unknown> | null) | undefined,
  ): () => Promise<A> {
    if (first === undefined) return () => this.#host.intake.take(req);
    return async () => {
      const context = this.#host.context();
      const ledger = this.#host.ledger();
      if (context !== null && ledger !== null) {
        const before = first(context, ledger);
        if (before !== null) await this.#host.intake.take(before);
      }
      return this.#host.intake.take(req);
    };
  }

  /**
   * Outside any lock turn. `null`: nothing opens, the asker goes on in this
   * turn; else it resolves once open and caught up.
   */
  ask(asker: Asker): Promise<void> | null {
    const rule = RULES[asker.kind];
    if (
      rule.k9UnlockedBaselineWriteOnListingFailed &&
      this.#host.ledger()?.listingFailed === true
    ) {
      this.#open.baselineOwed = true;
    }
    const owedAtStart = rule.consumesWakeAtStart ? this.#open.consumeWakeAtStart() : false;
    const decision = decideWake(
      asker.kind,
      {},
      this.#facts({
        policy: () => this.#host.context()?.policy ?? this.#host.policy(),
        owedAtStart: () => owedAtStart,
        ...(asker.kind === "named-wait"
          ? {
              namedWait: (wakesDormant: boolean) =>
                decideNamedWake(asker.paths, asker.read, this.#namedWaitInput(), wakesDormant),
            }
          : {}),
      }),
    );
    const opening = this.#carryOutOutside(rule, decision);
    if (rule.launchesListing) this.#listing.launch(owedAtStart);
    return opening;
  }

  /**
   * Inside the caller's lock turn: what must run in the turn runs now, the
   * rest after it, tracked. An asker whose part in the turn awaits nothing
   * answers synchronously, as the code it replaced did (review 0.1.692 S2):
   * `retry-taken`, `revision` and `commit-ask` return nothing, and
   * `head-move` returns `null` when no commit group owes a baseline.
   */
  inTurn(asker: Extract<TurnAsker, { kind: "start" }>, turn: Turn): Promise<void>;
  inTurn(asker: Extract<TurnAsker, { kind: "head-move" }>, turn: Turn): Promise<void> | null;
  inTurn(
    asker: Extract<TurnAsker, { kind: "retry-taken" | "revision" | "commit-ask" }>,
    turn: Turn,
  ): void;
  inTurn(asker: TurnAsker, turn: Turn): Promise<void> | null | undefined {
    if (asker.kind === "start") {
      const start = this.#open.startInTurn(turn.context, turn.ledger, (owedAtStart) => {
        const decision = decideWake(
          "start",
          {},
          this.#facts({ policy: () => turn.context.policy, owedAtStart: () => owedAtStart }),
        );
        return this.#carryOutInTurn(RULES.start, decision, turn, false) ?? undefined;
      });
      if (!RULES.start.k10SkipDormantListing) {
        return start.then(() => {
          if (this.#host.dormantListing() !== undefined) {
            this.#listing.launch(this.#open.wakeAtStart);
          }
        });
      }
      return start;
    }
    const rule = RULES[asker.kind];
    const payload: WakePayload = asker.kind === "commit-ask" ? { group: asker.group } : {};
    const decision = decideWake(
      asker.kind,
      payload,
      this.#facts({
        policy: () => turn.context.policy,
        ...(asker.kind === "revision"
          ? {
              hasTestRelevantChange: () =>
                changesTestRelevant(
                  asker.changes,
                  turn.context,
                  turn.ledger,
                  this.#open.listedUnproven,
                ),
            }
          : {}),
      }),
    );
    return this.#carryOutInTurn(rule, decision, turn, asker.kind === "head-move");
  }

  #onLeaseBind(): void {
    if (this.#host.closed() || this.#host.context() === null) return;
    const rule = RULES["lease-bind"];
    const decision = decideWake("lease-bind", {}, this.#facts());
    this.#carryOutEvent(rule, decision);
    if (rule.requeuesLeaseWaited) this.#open.requeueLeaseWaited();
    if (rule.replaysLeaseOwed) this.#open.replayLeaseOwed();
  }

  #onListingApplied(): void {
    const rule = RULES["listing-applied"];
    const decision = decideWake("listing-applied", {}, this.#facts());
    this.#carryOutEvent(rule, decision);
  }

  #carryOutOutside(rule: WakeRule, decision: WakeDecision | null): Promise<void> | null {
    if (rule.abortsListing === "always") this.#listing.abort();
    if (decision === null) return null;
    if (rule.rememberBeforeStart && this.#host.context() === null) {
      this.#open.rememberWake();
      return null;
    }
    switch (decision.route) {
      case "awaited":
        return this.#open.wake(decision);
      case "after-turn":
        this.#open.wakeLater(decision);
        return null;
      case "in-turn":
        throw new Error("wake route in-turn requires a lock turn");
    }
  }

  #carryOutInTurn(
    rule: WakeRule,
    decision: WakeDecision | null,
    turn: Turn,
    nullWhenNone: boolean,
  ): Promise<void> | null | undefined {
    const none = nullWhenNone ? null : undefined;
    if (rule.abortsListing === "always") this.#listing.abort();
    if (decision === null) return none;
    if (rule.rememberBeforeStart && this.#host.context() === null) {
      this.#open.rememberWake();
      return none;
    }
    switch (decision.route) {
      case "in-turn":
        return this.#open.wake(decision, turn);
      case "after-turn":
        this.#open.wakeLater(decision);
        return none;
      case "awaited":
        throw new Error("wake route awaited requires an outside-turn caller");
    }
  }

  #carryOutEvent(rule: WakeRule, decision: WakeDecision | null): void {
    if (rule.abortsListing === "always") this.#listing.abort();
    if (decision === null) return;
    if (rule.rememberBeforeStart && this.#host.context() === null) {
      this.#open.rememberWake();
      return;
    }
    switch (decision.route) {
      case "after-turn":
        this.#open.wakeLater(decision);
        return;
      case "awaited":
        throw new Error("wake route awaited requires an awaiting caller");
      case "in-turn":
        throw new Error("wake route in-turn requires a lock turn");
    }
  }

  #facts(overrides?: Partial<WakeFacts>): WakeFacts {
    return {
      policy: () => this.#host.policy(),
      started: () =>
        !this.#host.closed() && this.#host.context() !== null && this.#host.ledger() !== null,
      baselineOwed: () => this.#open.baselineOwed,
      workOwes: () => this.#host.work.owes(),
      remoteDormant: () => this.#open.remoteDormant(),
      keyingDeferred: () => this.#open.keyingDeferred(),
      gateOwing: (runners) => (this.#host.gate?.owing(runners).length ?? 0) > 0,
      ...overrides,
    };
  }

  #namedWaitInput(): NamedWakeInput {
    return {
      context: this.#host.context(),
      ledger: this.#host.ledger(),
      gate: this.#host.gate,
      baselineOwed: this.#open.baselineOwed,
      workOwes: this.#host.work.owes(),
      listedUnproven: this.#open.listedUnproven,
    };
  }

  /**
   * `deferred`: background runner work is owed, not queued (D14.2).
   * `holdsTiers`: the admission fact `remoteDormant` (D28.5).
   */
  facts(): { readonly deferred: boolean; readonly holdsTiers: boolean } {
    return {
      deferred: this.#open.runnerDeferred(),
      holdsTiers: this.#open.baselineOwed && this.#open.remoteDormant(),
    };
  }

  /** D29.1: the dormant listing was applied, dropped or never started. */
  listingSettled(): Promise<void> {
    return this.#listing.settled();
  }

  close(): void {
    this.#unsubBound?.();
    this.#unsubBound = null;
    this.#open.close();
    this.#listing.close();
  }
}
