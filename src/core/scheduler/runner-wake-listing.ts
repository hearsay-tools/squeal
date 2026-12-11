import type { DormantListingCall } from "../types/dormant-listing.js";
import { dormantLookup } from "./bootstrap.js";
import type { SchedulerContext } from "./context.js";
import { DormantListingTask, type ListingBegan } from "./dormant-listing.js";
import type { Ledger } from "./ledger.js";
import type { Mutex } from "./mutex.js";
import type { RunnerWorkBusy } from "./refine-apply.js";

/*
 * Row 011-459: the dormant listing's launch, drop reasons and apply
 * (`#listDormant` and `#listingDropped` moved out of `TierScheduler`).
 */

/** What the listing controller reads and calls in `RunnerWake`. */
export interface WakeListingPorts {
  readonly lock: Mutex;
  call(): DormantListingCall | undefined;
  context(): SchedulerContext | null;
  ledger(): Ledger | null;
  closed(): boolean;
  baselineOwed(): boolean;
  awaitingInstall(): boolean;
  reinstalled(): boolean;
  remoteDormant(): boolean;
  keyingDeferred(): boolean;
  track<T>(work: () => Promise<T>): Promise<T>;
  waitForCall<T>(answer: Promise<T>): Promise<T>;
  installStamp(): Promise<string>;
  onListed(): void;
  wakeDormant(): void;
  pump(): void;
  log(line: string): void;
  backgroundError(subject: string, error: unknown): void;
  /** Row 011-498: how a refused apply waits for a busy store (spec 021 D2); absent, the store's own wait. */
  busy?(): RunnerWorkBusy | undefined;
}

export class RunnerWakeListing {
  readonly #task = new DormantListingTask();

  constructor(private readonly ports: WakeListingPorts) {}

  /** D29.1: resolves once the listing was applied, dropped, answered `null`, or never started. */
  settled(): Promise<void> {
    return this.#task.settled();
  }

  /** D28.3: a wake ends the dormant listing at once. */
  abort(): void {
    this.#task.abort();
  }

  /** D28.3: close ends the dormant listing; its apply turn finds it closed. */
  close(): void {
    this.#task.abort();
    if (!this.#task.running) this.#task.skip();
  }

  /**
   * Spec 026 D28.1 (row 026-67): once the start left its lock, the listing
   * of a dormant worktree runs as a tracked task when the start keyed
   * nothing (`deferredStart`), the remote is dormant, nothing was owed at
   * start, the policy keys without a request and no install is awaited.
   */
  launch(owedAtStart: boolean): void {
    const call = this.ports.call();
    const ledger = this.ports.ledger();
    const context = this.ports.context();
    if (!this.#eligible(call, context, ledger, owedAtStart)) {
      this.#task.skip();
      return;
    }
    this.#task.launch({
      call: call as DormantListingCall,
      track: (work) => this.ports.track(work),
      waitForCall: (answer) => this.ports.waitForCall(answer),
      lock: this.ports.lock,
      begin: async () => ({
        revision: (ledger as Ledger).revision.number,
        install: await this.ports.installStamp(),
      }),
      dropped: (began) => this.#dropped(ledger as Ledger, began),
      // Row 011-498: a refused apply's runtime reconciliation moved the revision; no edit did.
      refused: (began) => ({ ...began, revision: (ledger as Ledger).revision.number }),
      busy: () => this.ports.busy?.(),
      apply: async (listing) => {
        const ctx = context as SchedulerContext;
        const looked = await dormantLookup(ctx, ledger as Ledger, listing);
        this.ports.onListed();
        // D28.4: an unconfirmed inherited failure is owed work, and so is a miss under run-missing.
        const runsMissing = ctx.policy.baseline.onStart === "lookup-then-run-missing";
        if (looked.heldFail || (runsMissing && looked.misses > 0)) this.ports.wakeDormant();
      },
      applied: () => this.ports.pump(),
      log: (line) => this.ports.log(line),
      error: (subject, error) => this.ports.backgroundError(subject, error),
    });
  }

  #eligible(
    call: DormantListingCall | undefined,
    context: SchedulerContext | null,
    ledger: Ledger | null,
    owedAtStart: boolean,
  ): boolean {
    if (call === undefined || owedAtStart || context === null || ledger === null) return false;
    if (this.ports.closed() || !this.ports.baselineOwed() || this.ports.awaitingInstall()) {
      return false;
    }
    return this.ports.remoteDormant() && !this.ports.keyingDeferred();
  }

  /** D28.3: why the listing is dropped in its apply turn; `null` when it applies. */
  async #dropped(ledger: Ledger, began: ListingBegan): Promise<string | null> {
    if (this.ports.closed()) return "the scheduler closed";
    if (this.ports.awaitingInstall() || this.ports.reinstalled()) return "an install is awaited";
    if (!this.ports.baselineOwed()) return "the baseline ran";
    if (!this.ports.remoteDormant()) return "the remote woke";
    if (ledger.revision.number !== began.revision) return "the revision moved";
    if ((await this.ports.installStamp()) !== began.install) return "an install happened";
    return null;
  }
}
