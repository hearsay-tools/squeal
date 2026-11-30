import { describe, expect, it } from "vitest";
import type { DormantListingClock } from "../../src/core/daemon/dormant-listing.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { type FakeAdapter, fakeAdapter, listing, permitDir } from "./dormant-listing-fixture.js";

/*
 * Spec 026 D27.4 (row 026-66 repair, review 0.1.680): an abort at any point
 * of the call answers `null`, and leaves no host. Before the repair an
 * abort between the permit's grant and the abort listener was missed:
 * `call(signal)`, then `abort()` at once, started a host and answered a
 * listing. Each case aborts at one await point; the adapters are fakes.
 */

/** A clock whose deadline is a whole minute of real time: only the abort ends a case. */
const SLOW_CLOCK: DormantListingClock = {
  now: () => Date.now(),
  sleep: (ms, signal) =>
    new Promise((resolve) => {
      if (signal.aborted) return resolve();
      const timer = setTimeout(done, Math.max(ms, 60_000));
      function done() {
        clearTimeout(timer);
        signal.removeEventListener("abort", done);
        resolve();
      }
      signal.addEventListener("abort", done, { once: true });
    }),
};

/** The call over one fake Vitest adapter that `make` builds with the abort in hand. */
async function abortedAt(
  make: (abort: () => void) => FakeAdapter,
): Promise<{ answer: unknown; adapter: FakeAdapter; signals: AbortSignal[] }> {
  const controller = new AbortController();
  const adapter = make(() => controller.abort());
  const signals: AbortSignal[] = [];
  const { call } = listing({
    permitDir: permitDir(),
    clock: SLOW_CLOCK,
    vitest: async (signal) => {
      signals.push(signal);
      return adapter;
    },
  });
  const answer = await call(controller.signal);
  return { answer, adapter, signals };
}

describe("an abort at each await point of the dormant listing (review 0.1.680)", () => {
  it("answers null and starts no host when the abort follows the call at once", async () => {
    const controller = new AbortController();
    let started = 0;
    const { call } = listing({
      permitDir: permitDir(),
      clock: SLOW_CLOCK,
      vitest: async () => {
        started++;
        return fakeAdapter("vitest", ["unit"]);
      },
    });
    const answer = call(controller.signal);
    controller.abort();
    expect(await answer).toBeNull();
    expect(started, "no host started").toBe(0);
  });

  it("answers null and closes the host when the abort comes while it starts", async () => {
    const controller = new AbortController();
    const adapter = fakeAdapter("vitest", ["unit"]);
    let given: AbortSignal | undefined;
    const { call } = listing({
      permitDir: permitDir(),
      clock: SLOW_CLOCK,
      vitest: async (signal) => {
        given = signal;
        controller.abort();
        return adapter;
      },
    });
    expect(await call(controller.signal)).toBeNull();
    expect(given?.aborted, "the start was told to end").toBe(true);
    expect(adapter.calls).toEqual(["close"]);
  });

  it("ends a start that never resolves on its own: it gets the abort", async () => {
    const controller = new AbortController();
    const { call } = listing({
      permitDir: permitDir(),
      clock: SLOW_CLOCK,
      vitest: (signal) =>
        new Promise<RunnerAdapter>((_, reject) => {
          signal.addEventListener("abort", () => reject(new Error("host killed")), {
            once: true,
          });
        }),
    });
    setTimeout(() => controller.abort(), 20);
    const before = Date.now();
    expect(await call(controller.signal)).toBeNull();
    expect(Date.now() - before).toBeLessThan(1_000);
  });

  it("answers null when the abort comes during environment()", async () => {
    const { answer, adapter } = await abortedAt((abort) =>
      fakeAdapter("vitest", ["unit"], { environment: async () => abort() }),
    );
    expect(answer).toBeNull();
    expect(adapter.calls).toEqual(["environment", "close"]);
  });

  it("answers null when the abort comes during testFiles()", async () => {
    const { answer, adapter } = await abortedAt((abort) =>
      fakeAdapter("vitest", ["unit"], { testFiles: async () => abort() }),
    );
    expect(answer).toBeNull();
    expect(adapter.calls).toEqual(["environment", "testFiles", "close"]);
  });

  it("answers null when the abort comes once every answer is in", async () => {
    const controller = new AbortController();
    const adapter = fakeAdapter("vitest", ["unit"], {
      close: async () => controller.abort(),
    });
    const { call } = listing({
      permitDir: permitDir(),
      clock: SLOW_CLOCK,
      vitest: async () => adapter,
    });
    expect(await call(controller.signal)).toBeNull();
    expect(adapter.calls).toEqual(["environment", "testFiles", "omittedTestFiles", "close"]);
  });
});
