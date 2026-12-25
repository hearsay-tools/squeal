import type { DormantListingClock } from "../../src/core/daemon/dormant-listing.js";

/**
 * A listing's time without its deadline of `deadlineMs`, 10 s (row 032-558),
 * for a case that needs the answer and not the bound. The runner hosts of
 * these tests start from the sources: 6 s on two free CPUs, over 10 s beside a
 * CI shard's other files. The case's own timeout ends a hang. The deadline has
 * its own tests: `dormant-listing.test.ts`, and a hung host in
 * `dormant-listing-host.test.ts`. The type import only: a mock of the listing's
 * module loads this file, and a value import from there would wait for itself.
 */
export const withoutDeadline = (deadlineMs: number): DormantListingClock => ({
  now: () => Date.now(),
  sleep: (ms, signal) =>
    new Promise((resolve) => {
      if (signal.aborted) return resolve();
      const timer = ms === deadlineMs ? undefined : setTimeout(() => done(), ms);
      const done = (): void => {
        clearTimeout(timer);
        signal.removeEventListener("abort", done);
        resolve();
      };
      signal.addEventListener("abort", done, { once: true });
    }),
});
