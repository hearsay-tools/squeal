import type { CheckRunner } from "../types/check-groups.js";
import type { RelativePath } from "../types/common.js";
import type { SyncRead } from "../types/daemon.js";
import type { DormantListingCall } from "../types/dormant-listing.js";
import type { FileChange } from "../types/revision.js";
import type { SchedulerContext } from "./context.js";
import type { Ledger } from "./ledger.js";
import type { NowRequest, Request } from "./request-intake-types.js";
import { ALL_RUNNERS } from "./runner-gate.js";
import { RunnerWakeListing } from "./runner-wake-listing.js";
import { RunnerWakeOpen, type WakeOpenHost } from "./runner-wake-open.js";
import {
  decideNamedWake,
  doesDormantWake,
  RULES,
  resolveOpens,
  resolveOwedKey,
  stopWakeRunners,
} from "./runner-wake-rules.js";

/*
 * Row 011-459 / 011-460 (spec 011 `research/runner-wake.md`; GLOSSARY "Runner wake"):
 * the one module that holds a scheduler's wake state and decides every
 * runner wake. `TierScheduler` asks it through `take`, `ask` and `inTurn`.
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
        RULES["lease-bind"].k5ReplayAllWithoutKey
          ? this.#takeRequest(req, { runners: ALL_RUNNERS, owe: undefined })
          : this.take(req),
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
      wakeDormant: () => this.#open.wakeDormant(RULES["listing-applied"]),
      pump: () => host.pump(),
      log: (line) => host.log?.(line),
      backgroundError: (subject, error) => host.backgroundError(subject, error),
    });
    // Spec 026 D21.3 (row 026-54): a stack that waited for a lease got one.
    this.#unsubBound = host.gate?.onRemoteBound(() => this.#open.remoteBound()) ?? null;
  }

  /** A request: its declared wake, then the intake. Synchronous for a `NowRequest`. */
  take<A>(request: NowRequest<A>): A;
  take<A, P>(request: Request<A, P>): Promise<A>;
  take<A, P>(request: NowRequest<A> | Request<A, P>): A | Promise<A> {
    if ("now" in request.store) return this.#host.intake.take(request as NowRequest<A>);
    return this.#takeRequest(request as Request<A, P>);
  }

  #takeRequest<A, P>(
    req: Request<A, P>,
    replay?: { readonly runners: readonly CheckRunner[]; readonly owe: undefined },
  ): Promise<A> {
    const rule = req.runnerWake;
    if ("skip" in rule) return this.#host.intake.take(req);
    if (replay === undefined && rule.whileDeferred !== undefined && this.#open.runnerDeferred()) {
      const context = this.#host.context();
      const ledger = this.#host.ledger();
      if (context === null || ledger === null || !rule.whileDeferred.onlyIf(context, ledger)) {
        return Promise.resolve(rule.whileDeferred.else);
      }
    }
    const runners = replay?.runners ?? resolveOpens(this.#host.policy(), rule.open);
    const owe =
      replay !== undefined
        ? replay.owe
        : "owed" in rule.leaseWait
          ? resolveOwedKey(rule.leaseWait.owed, RULES.request)
          : undefined;
    const first = rule.first;
    const run =
      first === undefined
        ? () => this.#host.intake.take(req)
        : async () => {
            const context = this.#host.context();
            const ledger = this.#host.ledger();
            if (context !== null && ledger !== null) {
              const before = first(context, ledger);
              if (before !== null) await this.#host.intake.take(before);
            }
            return this.#host.intake.take(req);
          };
    if (replay === undefined && runners.length === 0 && !RULES.request.k8EmptyRunnersWakeBaseline) {
      return run();
    }
    return this.#open.afterWake(runners, req as Request<unknown, unknown>, run, owe);
  }

  /**
   * Outside any lock turn. `null`: nothing opens, the asker goes on in this
   * turn; else it resolves once open and caught up.
   */
  ask(asker: Asker): Promise<void> | null {
    switch (asker.kind) {
      case "started": {
        const owedAtStart = this.#open.wakeAtStart;
        if (this.#open.wakeAtStart) {
          this.#open.wakeAtStart = false;
          this.#open.wakeDormant(RULES.started);
        }
        if (RULES.started.launchesListing) this.#listing.launch(owedAtStart);
        return null;
      }
      case "stop": {
        if (this.#host.closed() || this.#host.context() === null || this.#host.ledger() === null) {
          return null;
        }
        const stopping = stopWakeRunners(this.#host.started().context.policy);
        const dormantOk = RULES.stop.wakesDormant || !this.#open.remoteDormant();
        if (stopping.length > 0 && dormantOk && this.#open.owesFor(stopping)) {
          return this.#open.wake(stopping, RULES.stop);
        }
        return null;
      }
      case "named-wait": {
        const wake = decideNamedWake(asker.paths, asker.read, {
          context: this.#host.context(),
          ledger: this.#host.ledger(),
          gate: this.#host.gate,
          baselineOwed: this.#open.baselineOwed,
          workOwes: this.#host.work.owes(),
          listedUnproven: this.#open.listedUnproven,
        });
        return wake === null ? null : this.#open.wake(wake, RULES["named-wait"]);
      }
      case "commit-wake": {
        if (
          RULES["commit-wake"].k9UnlockedBaselineWriteOnListingFailed &&
          this.#host.ledger()?.listingFailed === true
        ) {
          this.#open.baselineOwed = true;
        }
        return this.#open.wake(ALL_RUNNERS, RULES["commit-wake"]);
      }
    }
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
    switch (asker.kind) {
      case "start": {
        const start = this.#open.startInTurn(turn.context, turn.ledger);
        if (!RULES.start.k10SkipDormantListing) {
          return start.then(() => {
            if (this.#host.dormantListing() !== undefined) {
              this.#listing.launch(this.#open.wakeAtStart);
            }
          });
        }
        return start;
      }
      case "retry-taken":
        this.#open.wakeDormant(RULES["retry-taken"]);
        return undefined;
      case "head-move":
        return this.#open.headMoveInTurn(turn.context, turn.ledger);
      case "revision":
        if (this.#open.owesKeying() && !this.#open.runnerDeferred()) {
          this.#open.wakeLater([], RULES.revision);
        } else if (
          doesDormantWake(
            asker.changes,
            turn.context,
            turn.ledger,
            this.#host.policy(),
            this.#host.gate,
            this.#open.listedUnproven,
          )
        ) {
          this.#open.wakeDormant(RULES.revision);
        }
        return undefined;
      case "commit-ask": {
        const runners = resolveOpens(turn.context.policy, { group: asker.group });
        if (this.#open.owesFor(runners)) this.#open.wakeLater(runners, RULES["commit-ask"]);
        return undefined;
      }
    }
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
