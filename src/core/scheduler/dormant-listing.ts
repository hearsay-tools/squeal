import type { RevisionNumber } from "../types/common.js";
import type { DormantListing, DormantListingCall } from "../types/dormant-listing.js";
import type { Mutex } from "./mutex.js";

/*
 * Spec 026 D28.1, D28.3 (row 026-67): the local listing of a dormant
 * worktree, a tracked background task launched after the start. It calls the
 * daemon's listing holding no lock, then takes one lock turn that applies it
 * unless something changed meanwhile. A wake or the close aborts it. Its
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
        const applied = await ports.lock.run(async () => {
          const why = controller.signal.aborted ? "aborted" : await ports.dropped(began);
          if (why !== null) {
            ports.log(`dormant listing dropped: ${why}`);
            return false;
          }
          await ports.apply(listing);
          return true;
        }, "applying the dormant listing");
        if (applied) ports.applied();
      } catch (error) {
        ports.error("could not apply the dormant listing", error);
      } finally {
        this.#controller = null;
        this.#finish();
      }
    });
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
