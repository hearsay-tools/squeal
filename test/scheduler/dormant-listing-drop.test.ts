import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { keyingDeferred } from "../../src/core/scheduler/deferred-keying.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { DormantListing } from "../../src/core/types/dormant-listing.js";
import type { Policy } from "../../src/core/types/policy.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpSide, catchUpRepo } from "./catch-up-fixture.js";
import {
  A,
  B,
  calls,
  type DormantSideOptions,
  dormantSide,
  FILES,
  fakeListing,
  keyedBefore,
  keyOf,
  listingOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D28.1 and D28.3 (row 026-67): when the listing starts at all,
 * and when its result is dropped, leaving the state `deferredStart` made: the
 * scheduler closed, an install happened, the baseline ran, the remote woke or
 * the revision moved while it ran. `null`, an error and an abort change
 * nothing, and `dormantListingSettled` resolves in every case.
 */

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

/** `promise`, or a rejection after `ms`: a settle that never comes fails the test at once. */
function within<T>(promise: Promise<T>, ms = 5_000): Promise<T> {
  return Promise.race([
    promise,
    new Promise<T>((_, reject) => setTimeout(() => reject(new Error(`not within ${ms} ms`)), ms)),
  ]);
}

/** A dormant worktree beside a keyed one, its listing `answer`, held until released when `held`. */
async function beside(
  answer: () => Promise<DormantListing | null> = () => listingOf(),
  held = false,
  options: Partial<DormantSideOptions> = {},
) {
  const before = await keyedBefore();
  const listing = fakeListing(answer, held);
  const log: string[] = [];
  const dormant = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    listing: listing.call,
    policy: LOOKUP_ONLY,
    log: (line) => log.push(line),
    ...options,
  });
  return { ...dormant, listing, log };
}

/** Nothing of the listing was applied: no file keyed, no result adopted, no runner call. */
function unlisted(side: CatchUpSide, counts: Map<string, number>): void {
  expect(keyOf(side, A), "no key").toBeNull();
  expect(side.current(A) || side.current(B), "no result adopted").toBe(false);
  expect(calls(counts), "no runner call").toEqual({});
}

describe("a dormant listing dropped in its apply turn (spec 026 D28.3)", {
  timeout: 60_000,
}, () => {
  it("the scheduler closed: the close aborts it and nothing is applied", async () => {
    const { side, counts, listing, log } = await beside(undefined, true);
    await side.scheduler.close();
    await within(side.scheduler.dormantListingSettled());
    expect(listing.signals[0]?.aborted, "the close aborted the call").toBe(true);
    listing.release();
    await side.rest();
    unlisted(side, counts);
    expect(log.some((line) => line.includes("aborted"))).toBe(true);
  });

  it("an install happened", async () => {
    const { side, counts, listing, log } = await beside(undefined, true);
    mkdirSync(join(side.root, "node_modules", "pkg"), { recursive: true });
    listing.release();
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    unlisted(side, counts);
    expect(log).toContain("dormant listing dropped: an install happened");
  });

  it("an installed lockfile present from start is not mistaken for an install after pump's check", async () => {
    const repo = catchUpRepo(FILES, ["docs/foo.md"]);
    mkdirSync(join(repo.main, ".git/info"), { recursive: true });
    writeFileSync(join(repo.main, ".git/info/exclude"), "node_modules/\n");
    for (const root of [repo.main, repo.other]) {
      mkdirSync(join(root, "node_modules/.pnpm"), { recursive: true });
      writeFileSync(join(root, "node_modules/.pnpm/lock.yaml"), "lockfileVersion: '9.0'\n");
    }
    const before = await keyedBefore({ repo });
    const listing = fakeListing(() => listingOf(), true);
    const log: string[] = [];
    const { side, counts, remote } = await dormantSide({
      repo: before.repo,
      root: before.repo.other,
      listing: listing.call,
      policy: LOOKUP_ONLY,
      log: (line) => log.push(line),
    });
    // Let `#pump()` finish its initial `read-install` (`InstallStamps.check`) while the listing is in flight.
    await side.rest();
    listing.release();
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    expect(log).not.toContain("dormant listing dropped: an install happened");
    expect(calls(counts), "no runner call").toEqual({});
    expect(remote.wakes(), "no wake").toBe(0);
    expect(side.current(A) && side.current(B), "stored results adopted").toBe(true);
  });

  it("a lockfile rewrite during the listing drops it as an install", async () => {
    const before = await keyedBefore();
    mkdirSync(join(before.repo.main, ".git/info"), { recursive: true });
    writeFileSync(join(before.repo.main, ".git/info/exclude"), "node_modules/\n");
    mkdirSync(join(before.repo.other, "node_modules/.pnpm"), { recursive: true });
    const lockfile = join(before.repo.other, "node_modules/.pnpm/lock.yaml");
    writeFileSync(lockfile, "lockfileVersion: '9.0'\n");
    const listing = fakeListing(() => listingOf(), true);
    const log: string[] = [];
    const { side, counts } = await dormantSide({
      repo: before.repo,
      root: before.repo.other,
      listing: listing.call,
      policy: LOOKUP_ONLY,
      log: (line) => log.push(line),
    });
    await side.rest();
    writeFileSync(lockfile, "lockfileVersion: '9.0'\nimporters: {}\n");
    listing.release();
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    unlisted(side, counts);
    expect(log).toContain("dormant listing dropped: an install happened");
  });

  it("the remote woke outside the scheduler", async () => {
    const { side, counts, listing, log, gate } = await beside(undefined, true);
    await gate.wakeRemote();
    listing.release();
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    unlisted(side, counts);
    expect(log).toContain("dormant listing dropped: the remote woke");
  });

  it("the revision moved: a docs edit, which wakes nothing", async () => {
    const { side, counts, listing, log, remote } = await beside(undefined, true);
    await side.edit("watch", "docs/foo.md");
    listing.release();
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    unlisted(side, counts);
    expect(remote.wakes()).toBe(0);
    expect(log).toContain("dormant listing dropped: the revision moved");
  });

  it.each([
    [
      "a waiting read of a closure path",
      (s: CatchUpSide) => s.scheduler.readers?.(["src/core.ts"]),
    ],
    ["a code edit", (s: CatchUpSide) => s.edit("watch", "src/core.ts")],
  ])("a wake during the call, %s, aborts it at once; the baseline runs", async (_, wake) => {
    const { side, listing, remote } = await beside(undefined, true);
    await wake(side);
    // The call never heeds its signal: the abort alone settles the task.
    await within(side.scheduler.dormantListingSettled());
    expect(listing.signals[0]?.aborted).toBe(true);
    expect(remote.wakes()).toBe(1);
    listing.release();
    await side.rest();
    // B's content is unchanged: the woken baseline confirms its stored result.
    await expect.poll(() => side.current(B), { timeout: 20_000 }).toBe(true);
  });
});

describe("a dormant listing that answers nothing (spec 026 D27.5)", { timeout: 60_000 }, () => {
  it("null changes nothing", async () => {
    const { side, counts, listing, remote } = await beside(async () => null);
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    expect(listing.calls()).toBe(1);
    unlisted(side, counts);
    expect(remote.wakes()).toBe(0);
  });

  it("an error in the call changes nothing and writes one log line", async () => {
    const { side, counts, log } = await beside(async () => {
      throw new Error("host gone");
    });
    await within(side.scheduler.dormantListingSettled());
    await side.rest();
    unlisted(side, counts);
    expect(log).toEqual(["dormant listing failed: Error: host gone"]);
  });
});

describe("when no dormant listing starts (spec 026 D28.1)", { timeout: 60_000 }, () => {
  const MANUAL: CheckGroup = { name: "unit", runner: "vitest", at: "manual" };

  it.each<[string, Partial<DormantSideOptions>]>([
    ["work owed at start: a dirty closure path", { dirty: "src/core.ts" }],
    ["a policy that defers its keying", { policy: { ...RUN_MISSING, checks: [MANUAL] } }],
    ["no remote lane", { dormant: false }],
  ])("%s", async (_, options) => {
    const { side, listing, policy } = await beside(undefined, false, options);
    if (options.policy !== undefined) expect(keyingDeferred(policy)).toBe(true);
    await within(side.scheduler.dormantListingSettled());
    expect(listing.calls()).toBe(0);
  });

  it("no option: settled at once", async () => {
    const before = await keyedBefore();
    const { side } = await dormantSide({ repo: before.repo, root: before.repo.other });
    await within(side.scheduler.dormantListingSettled());
    expect(keyOf(side, A)).toBeNull();
  });
});
