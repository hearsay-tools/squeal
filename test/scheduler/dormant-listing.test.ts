import { describe, expect, it } from "vitest";
import type { DormantListing, DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { type CatchUpFile, CatchUpRunner } from "./catch-up-fixture.js";
import { A, B, calls, dormantSide, FILES, keyedBefore } from "./dormant-fixture.js";

/*
 * Spec 026 D28 (row 026-67): after a clean dormant start the scheduler
 * calls the daemon's listing with no lock held, then applies it in one lock
 * turn: the listed files keyed from stored closures, and every stored result
 * current for this content adopted, with no runner call of its own and no
 * wake. The baseline stays owed.
 */

/** What the daemon's listing answers for `files`: the local adapters' environments and files. */
async function listingOf(files: readonly CatchUpFile[] = FILES): Promise<DormantListing> {
  const runner = new CatchUpRunner(files);
  return {
    environments: await runner.environment(),
    testFiles: await runner.testFiles(),
    omitted: 0,
  };
}

/** A fake `dormantListing`, its calls and signals kept. */
function fakeListing(
  answer: (signal: AbortSignal) => Promise<DormantListing | null> = () => listingOf(),
) {
  const signals: AbortSignal[] = [];
  const call: DormantListingCall = (signal) => {
    signals.push(signal);
    return answer(signal);
  };
  return { call, signals, calls: () => signals.length };
}

describe("the dormant listing applied (spec 026 D28)", { timeout: 60_000 }, () => {
  it("a clean dormant start lists its files and adopts stored results with no runner call", async () => {
    const { repo } = await keyedBefore();
    const listing = fakeListing();
    const { side, counts, remote } = await dormantSide({
      repo,
      root: repo.other,
      listing: listing.call,
    });
    await side.scheduler.dormantListingSettled();
    await side.rest();
    expect(listing.calls(), "listed once").toBe(1);
    expect(calls(counts), "no runner call of the scheduler's own").toEqual({});
    expect(remote.wakes(), "no wake").toBe(0);
    expect(side.current(A) && side.current(B), "stored results adopted").toBe(true);
  });
});
