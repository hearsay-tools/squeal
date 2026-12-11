import { retryWhileBusy } from "../store/busy.js";
import type { RevisionNumber } from "../types/common.js";
import type { DormantListing, DormantListingCall } from "../types/dormant-listing.js";
import type { Mutex } from "./mutex.js";
import type { RunnerWorkBusy } from "./refine-apply.js";

/*
 * Spec 026 D28.1, D28.3 (row 026-67): the local listing of a dormant
 * worktree, a tracked background task launched after the start. It calls the
 * daemon's listing holding no lock, then takes a lock turn that applies it
 * unless something changed meanwhile, tried again in that turn while a busy
 * store refuses it. A wake or the close aborts it. Its
 * settling (`settled`) is what the CI reader waits for (D29.1): applied,
 * dropped, answered `null`, or never started.
 */

/** What the task reads and calls in the scheduler. */
export interface DormantListingPorts {
  readonly call: DormantListingCall;
  /** `Wakes.track`: the task is a piece of the scheduler's work. */
  readonly track: <T>(work: () => Promise<T>) => Promise<T>;
  /**
   * `Wakes.waitFor` a run: while the daemon's hosts answer, the piece does
   * not count, as a runner's run is set aside from a rest (row 011-352).
   */
  readonly waitForCall: <T>(call: Promise<T>) => Promise<T>;
  readonly lock: Mutex;
  /** D28.3: what the apply turn compares, read as the listing begins. */
  readonly begin: () => Promise<ListingBegan>;
  /** D28.3: why the result is dropped in the apply turn, `null` to apply. */
  readonly dropped: (began: ListingBegan) => Promise<string | null>;
  /** Applies the listing in the lock turn (`dormantLookup`, then D28.4's wake). */
  readonly apply: (listing: DormantListing) => Promise<void>;
  /** Row 011-498: the scheduler closed; a busy store's refusal is then thrown, not tried again. */
  readonly closed?: () => boolean;
  /** Row 011-498: the daemon's busy waits (spec 021 D2); absent, the store's own wait, untold. */
  readonly busy?: () => RunnerWorkBusy | undefined;
  /** After an applied listing: the pump. */
  readonly applied: () => void;
  /** The daemon's log: why nothing was applied. */
  readonly log: (line: string) => void;
  /** An error applying it (a store error): the scheduler's background error. */
  readonly error: (subject: string, error: unknown) => void;
}

/** What the worktree was as the listing began (D28.3). */
export interface ListingBegan {
  /** The ledger's revision. */
  readonly revision: RevisionNumber;
  /** `InstallStamps.stamp`: an install that moves it drops the listing. */
  readonly install: string;
}

export class DormantListingTask {
  #controller: AbortController | null = null;
  #settle: () => void = () => {};
  #done = false;
  readonly #settled = new Promise<void>((resolve) => {
    this.#settle = resolve;
  });

  /** Resolves once the listing was applied, dropped, answered `null`, or never started. */
  settled(): Promise<void> {
    return this.#settled;
  }

  /** The listing runs now: a wake or the close ends it at once. */
  get running(): boolean {
    return this.#controller !== null;
  }

  /** D28.1: no listing starts; it is settled. */
  skip(): void {
    this.#finish();
  }

  /** A wake or the close: the call ends at once, and nothing is applied. */
  abort(): void {
    this.#controller?.abort();
  }

  /** Launches the task, once; a skipped one never launches. */
  launch(ports: DormantListingPorts): void {
    if (this.#done || this.#controller !== null) return;
    const controller = new AbortController();
    this.#controller = controller;
    void ports.track(async () => {
      try {
        const began = await ports.begin();
        const listing = await ports.waitForCall(
          this.#list(ports.call, controller.signal, ports.log),
        );
        if (listing === null) return;
        if (await this.#applyTurn(ports, controller.signal, began, listing)) ports.applied();
      } catch (error) {
        ports.error("could not apply the dormant listing", error);
      } finally {
        this.#controller = null;
        this.#finish();
      }
    });
  }

  /**
   * The apply, in one lock turn; true once applied. Row 011-498 (gh-371,
   * dormant-listing-busy-apply): an apply a busy store refused is tried
   * again in the same turn (spec 021 D2), each try waiting at most the
   * daemon's slice, until it lands or the scheduler closes. Review wave-158
   * B1: a turn given up between tries left the refused try's keys, retirements and owed
   * ledger writes for another turn to commit, so an edit or a wake waits for
   * the turn as it waits behind the baseline's last commit. The turn drops a
   * listing an abort, the close, a revision move, a wake or an install made
   * stale before the first try; nothing moves the revision between tries.
   */
  #applyTurn(
    ports: DormantListingPorts,
    signal: AbortSignal,
    began: ListingBegan,
    listing: DormantListing,
  ): Promise<boolean> {
    return ports.lock.run(async () => {
      const why = signal.aborted ? "aborted" : await ports.dropped(began);
      if (why !== null) {
        ports.log(`dormant listing dropped: ${why}`);
        return false;
      }
      const busy = ports.busy?.();
      await retryWhileBusy(() => ports.apply(listing), {
        sliceMs: busy?.sliceMs,
        waits: busy?.waits,
        key: "scheduler:dormant-listing",
        what: "the dormant listing",
        // A close mid-retry throws, as before; the closing scheduler commits nothing more.
        stopped: () => ports.closed?.() === true,
      });
      return true;
    }, "applying the dormant listing");
  }

  /** The call; `null` on an abort or an error, which the call should never throw (D27.5). */
  async #list(
    call: DormantListingCall,
    signal: AbortSignal,
    log: (line: string) => void,
  ): Promise<DormantListing | null> {
    // An abort settles the task at once, whether or not the call heeds its signal.
    let off = () => {};
    const aborted = new Promise<null>((resolve) => {
      const on = () => resolve(null);
      signal.addEventListener("abort", on, { once: true });
      off = () => signal.removeEventListener("abort", on);
    });
    const answer = Promise.resolve().then(() => call(signal));
    // A call that fails after an abort ended the wait is no unhandled rejection.
    answer.catch(() => {});
    try {
      const listing = await Promise.race([answer, aborted]);
      if (!signal.aborted) return listing;
      log("dormant listing ended: a wake or the close aborted it");
      return null;
    } catch (error) {
      log(`dormant listing failed: ${String(error)}`);
      return null;
    } finally {
      off();
    }
  }

  #finish(): void {
    this.#done = true;
    this.#settle();
  }
}
