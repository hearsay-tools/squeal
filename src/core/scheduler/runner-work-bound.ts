import { CLAIM_GRACE_MS, CLAIM_UNBOUNDED_MS } from "./claims.js";
import type { SchedulerContext } from "./context.js";
import type { WakeSlot, Wakes } from "./wakes.js";

/** Past the run a runner-part call may wait for, what the call itself may take: a recreate's start included. */
export const RUNNER_PART_MARGIN_MS = 60_000;

/**
 * The longest one runner-part call is awaited (review wave-13r B2, task
 * 001-228). A recreate waits for the run in flight (task 001-150), which
 * settles within `runner.timeoutMs` and the Vitest adapter's graces, so the
 * bound is that plus `RUNNER_PART_MARGIN_MS`; with no run timeout, as a
 * claim's waiter, `CLAIM_UNBOUNDED_MS`.
 */
export function runnerPartBoundMs(timeoutMs: number | null): number {
  return (timeoutMs ?? CLAIM_UNBOUNDED_MS) + CLAIM_GRACE_MS + RUNNER_PART_MARGIN_MS;
}

/**
 * A fresh bound for one runner part of `context`: a revision's refinement,
 * a `run --all` retry or a baseline (task 001-259), each of which a wait
 * may be queued behind. `SchedulerOptions.runnerPartMs`, or else
 * `runnerPartBoundMs` of the policy's run timeout. `whole`: that bound
 * holds for the part's calls together (row 026-108 S4).
 */
export function runnerPartBound(
  context: Pick<SchedulerContext, "runnerPartMs" | "policy" | "wakes">,
  options: { readonly whole?: true } = {},
): RunnerPartBound {
  return new RunnerPartBound(
    context.runnerPartMs ?? runnerPartBoundMs(context.policy.runner.timeoutMs),
    context.wakes,
    options,
  );
}

/**
 * The bound on the calls of one runner part. A call past `ms` is abandoned:
 * it rejects, so `tryRunner` notes it and the caller takes it as failed, and
 * the revision proceeds. A runner that answers its calls in order answers
 * none after the abandoned one before it, so the later calls of the same
 * runner part are not made and fail at once with the same reason; the next
 * runner part calls the runner again.
 *
 * Row 026-108 S4: with `whole`, `ms` bounds the part's calls together, from
 * its first call: calls that each answer within `ms` no longer add up past
 * it. Its one wake leaves the loop at `end`.
 */
export class RunnerPartBound {
  #abandoned: string | null = null;
  readonly #wakes: Wakes;
  readonly #whole: boolean;
  /** With `whole`: the one wake of every call, stated at the first. */
  #wake: WakeSlot | null = null;
  /** With `whole`: the calls in flight, each rejected at that wake. */
  readonly #open = new Set<(error: Error) => void>();

  /**
   * `wakes` is the scheduler's loop, whose wake ends a call past its bound
   * (row 011-352), `ms` of elapsed time after the call (row 011-369), or
   * after the first call with `whole` (row 026-108 S4).
   */
  constructor(
    private readonly ms: number,
    wakes: Wakes,
    options: { readonly whole?: true } = {},
  ) {
    this.#wakes = wakes;
    this.#whole = options.whole === true;
  }

  /** Whether a call was abandoned past the bound. */
  get abandoned(): boolean {
    return this.#abandoned !== null;
  }

  call<T>(call: () => Promise<T>): Promise<T> {
    if (this.#abandoned !== null) return Promise.reject(new Error(this.#abandoned));
    const answer = call();
    // An answer after the bound is dropped, a rejection included.
    answer.catch(() => {});
    let reject: (error: Error) => void = () => {};
    const abandoned = new Promise<never>((_, rejected) => {
      reject = rejected;
    });
    const ended = this.#whole ? this.#joinWhole(reject) : this.#perCall(reject);
    // The runner works on its own meanwhile; the scheduler waits for the answer or this wake (row 011-362).
    const waited = this.#wakes.waitFor(
      { for: "wake", reason: "runner-part-bound" },
      Promise.race([answer, abandoned]),
    );
    return waited.finally(ended);
  }

  /** With `whole`: its wake leaves the loop, once the part's calls ended. Without, nothing. */
  end(): void {
    this.#wake?.drop();
    this.#wake = null;
  }

  #abandon(): Error {
    const within = `no answer within ${seconds(this.ms)}`;
    this.#abandoned ??= this.#whole
      ? `${within} for its calls together; the call was abandoned`
      : `${within}; the call was abandoned`;
    return new Error(this.#abandoned);
  }

  #perCall(reject: (error: Error) => void): () => void {
    const wake = this.#wakes.slot("runner-part-bound", () => reject(this.#abandon()));
    wake.after(this.ms);
    return () => wake.drop();
  }

  #joinWhole(reject: (error: Error) => void): () => void {
    this.#open.add(reject);
    if (this.#wake === null) {
      this.#wake = this.#wakes.slot("runner-part-bound", () => {
        const error = this.#abandon();
        for (const open of this.#open) open(error);
      });
      this.#wake.after(this.ms);
    }
    return () => this.#open.delete(reject);
  }
}

function seconds(ms: number): string {
  return ms >= 1_000 ? `${Math.round(ms / 1_000)} s` : `${ms} ms`;
}
