import { describe, expect, it } from "vitest";
import { readDaemonNotes } from "../../src/core/notes.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import type { Policy } from "../../src/core/types/policy.js";
import {
  type Refusals,
  refusals,
  refuseMeta,
  refuseTransactions,
  through,
} from "./busy-keying-fixture.js";
import type { CatchUpSide } from "./catch-up-fixture.js";
import {
  A,
  B,
  calls,
  dormantSide,
  fakeListing,
  keyedBefore,
  keyOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 011-498 (dormant-listing-busy-apply, spec 026 D28.3): a dormant
 * listing's apply turn that met a busy store logged `could not apply the
 * dormant listing` and settled, and the worktree read its tests not listed
 * until a code edit. It is now tried again in a fresh lock turn once the
 * store frees; each turn drops a listing something made stale meanwhile.
 */

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

/** `promise`, or a rejection after `ms`. */
function within<T>(promise: Promise<T>, ms = 10_000): Promise<T> {
  return Promise.race([
    promise,
    new Promise<T>((_, reject) => setTimeout(() => reject(new Error(`not within ${ms} ms`)), ms)),
  ]);
}

/** A dormant worktree beside a keyed one, its listing held until `release`. */
async function beside() {
  const before = await keyedBefore();
  const listing = fakeListing(undefined, true);
  const log: string[] = [];
  const made = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    listing: listing.call,
    policy: LOOKUP_ONLY,
    log: (line) => log.push(line),
    busy: true,
  });
  return { ...made, listing, log };
}

/** The notes of an apply that failed. */
function couldNot(side: CatchUpSide): string[] {
  return readDaemonNotes(side.store, side.worktreeId)
    .map((note) => note.text)
    .filter((text) => text.includes("could not apply the dormant listing"));
}

const omitted = (side: CatchUpSide, plan: Refusals) =>
  refuseMeta(side.store, omittedTestFilesMetaKey(side.worktreeId), plan);
const environments = (side: CatchUpSide, plan: Refusals) =>
  refuseTransactions(side.store, plan, through("setEnvironments", "scheduler/keying.ts"));

describe("a dormant listing whose apply meets a busy store (row 011-498)", {
  timeout: 60_000,
}, () => {
  it.each([
    ["its omitted count", omitted],
    ["its environments", environments],
  ])("refused at %s: applied once the store frees, with no code edit", async (_, refuse) => {
    const { side, counts, listing, log, remote } = await beside();
    const plan = refusals(3);
    const restore = refuse(side, plan);
    try {
      listing.release();
      await within(side.scheduler.dormantListingSettled());
      await side.rest();
    } finally {
      restore();
    }
    expect(plan.refused(), "the apply was refused").toBe(3);
    expect(couldNot(side)).toEqual([]);
    expect(log.filter((line) => line.startsWith("dormant listing dropped"))).toEqual([]);
    expect(side.current(A) && side.current(B), "stored results adopted").toBe(true);
    expect(keyOf(side, A)).not.toBeNull();
    expect(calls(counts), "no runner call").toEqual({});
    expect(remote.wakes(), "no wake").toBe(0);
  });

  it("the revision moved before the retry (an edit's refinement meanwhile): dropped", async () => {
    const { side, counts, listing, log, remote } = await beside();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = omitted(side, plan);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      // The lock is free between tries: a docs edit, which wakes nothing, moves the revision.
      await side.edit("watch", "docs/foo.md");
      plan.free();
      await within(side.scheduler.dormantListingSettled());
      await side.rest();
    } finally {
      restore();
    }
    expect(log).toContain("dormant listing dropped: the revision moved");
    expect(couldNot(side)).toEqual([]);
    expect(keyOf(side, A), "nothing applied").toBeNull();
    expect(side.current(A) || side.current(B), "no result adopted").toBe(false);
    expect(calls(counts), "no runner call").toEqual({});
    expect(remote.wakes()).toBe(0);
  });

  it("a wake before the retry: dropped, and the woken baseline keys the files", async () => {
    const { side, listing, log, remote } = await beside();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = omitted(side, plan);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      const edit = side.edit("watch", "src/core.ts");
      await expect.poll(() => remote.wakes(), { timeout: 10_000 }).toBe(1);
      plan.free();
      await edit;
      await within(side.scheduler.dormantListingSettled());
      await side.rest();
    } finally {
      restore();
    }
    expect(log.some((line) => line.startsWith("dormant listing dropped:"))).toBe(true);
    expect(couldNot(side)).toEqual([]);
    await expect.poll(() => keyOf(side, B), { timeout: 20_000 }).not.toBeNull();
    await expect.poll(() => side.current(B), { timeout: 20_000 }).toBe(true);
  });

  it("a close during the retry's backoff: dropped, nothing applied", async () => {
    const { side, counts, listing, log } = await beside();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = omitted(side, plan);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      await side.scheduler.close();
      await within(side.scheduler.dormantListingSettled());
    } finally {
      restore();
    }
    expect(log.some((line) => line.startsWith("dormant listing dropped:"))).toBe(true);
    expect(couldNot(side)).toEqual([]);
    expect(keyOf(side, A)).toBeNull();
    expect(calls(counts), "no runner call").toEqual({});
  });
});
