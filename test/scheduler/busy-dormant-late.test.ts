import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { readDaemonNotes } from "../../src/core/notes.js";
import { refusals, refuseTransactions, through } from "./busy-keying-fixture.js";
import { type CatchUpFile, type CatchUpSide, catchUpRepo } from "./catch-up-fixture.js";
import {
  A,
  B,
  calls,
  dormantSide,
  FILES,
  fakeListing,
  keyOf,
  listingOf,
} from "./dormant-fixture.js";
import { DATA, policyOf } from "./dormant-runtime-fixture.js";

/*
 * Row 011-498, review wave-158 B1: a dormant apply refused late, at its
 * commit after it keyed and settled, gave up the scheduler's lock between
 * tries with its keys, retirements and owed ledger writes in memory; an
 * edit meanwhile committed them, and the retry then dropped the listing as
 * stale, already published. The retry now stays in the apply's lock turn:
 * the edit waits for it, then refines over the applied listing. B is
 * runtime-selected (keyed tentatively, kept on a hit); `GONE`, which the
 * last daemon here keyed, is retired by the listing.
 */

const GONE = "test/gone.test.ts";
const ALL: readonly CatchUpFile[] = [...FILES, { path: GONE, ms: 10, imports: ["src/core.ts"] }];

/** The dormant lookup's commit (`Ledger.commitInSlices` under `dormantLookup`). */
const LOOKUP_COMMIT = (stack: string | undefined) =>
  through("commitInSlices", "scheduler/ledger.ts")(stack) &&
  through("dormantLookup", "scheduler/bootstrap.ts")(stack);

/** `promise`, or a rejection after `ms`. */
function within<T>(promise: Promise<T>, ms = 10_000): Promise<T> {
  return Promise.race([
    promise,
    new Promise<T>((_, reject) => setTimeout(() => reject(new Error(`not within ${ms} ms`)), ms)),
  ]);
}

/**
 * A worktree an earlier daemon here keyed and ran in full (`ALL`), then a
 * dormant start whose listing, held until released, no longer holds `GONE`.
 */
async function listedAgain() {
  const repo = catchUpRepo(ALL, ["docs/foo.md", DATA]);
  const first = await dormantSide({
    dormant: false,
    repo,
    root: repo.other,
    files: ALL,
    policy: policyOf(),
  });
  await first.side.scheduler.requestFullSuite();
  await expect
    .poll(() => ALL.every((file) => first.side.current(file.path)), { timeout: 20_000 })
    .toBe(true);
  await first.side.rest();
  await first.side.scheduler.close();
  const listing = fakeListing(() => listingOf(FILES), true);
  const log: string[] = [];
  const made = await dormantSide({
    repo,
    root: repo.other,
    // `GONE` is gone: the woken baseline's listing no longer holds it either.
    files: FILES,
    listing: listing.call,
    policy: policyOf(),
    log: (line) => log.push(line),
    busy: true,
  });
  expect(keyOf(made.side, A), "deferredStart keyed nothing").toBeNull();
  return { ...made, listing, log };
}

const rowOf = (side: CatchUpSide, path: string) =>
  side.store.testFileKeys.list(side.worktreeId).find((row) => row.testFile.path === path);
const statesOf = (side: CatchUpSide, path: string) =>
  side.store.knownStates.list(side.worktreeId).filter((state) => state.check.testPath === path);
const dropped = (log: readonly string[]) =>
  log.filter((line) => line.startsWith("dormant listing dropped"));
const couldNot = (side: CatchUpSide) =>
  readDaemonNotes(side.store, side.worktreeId)
    .map((note) => note.text)
    .filter((text) => text.includes("could not apply the dormant listing"));

/** The listing applied: A and B current at their keys, `GONE` retired, nothing run. */
function applied(side: CatchUpSide, counts: Map<string, number>): void {
  expect(keyOf(side, A), "A keyed").not.toBeNull();
  expect(keyOf(side, B), "B keyed: its tentative key found the stored pass").not.toBeNull();
  expect(side.current(A) && side.current(B), "stored results adopted").toBe(true);
  expect(rowOf(side, GONE), "GONE retired").toBeUndefined();
  expect(statesOf(side, GONE), "GONE's checks retired").toEqual([]);
  expect(calls(counts), "no runner call").toEqual({});
}

describe("a dormant apply refused at its commit (row 011-498, review B1)", {
  timeout: 90_000,
}, () => {
  it("an edit meanwhile waits for it: no drop, the listing lands, the edit refines after", async () => {
    const { side, counts, listing, log, remote } = await listedAgain();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = refuseTransactions(side.store, plan, LOOKUP_COMMIT);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      const latest = side.store.revisions.latest(side.worktreeId)?.number ?? 0;
      let edited = false;
      // A docs edit, which wakes nothing: its revision waits for the apply's lock turn.
      const edit = side.edit("watch", "docs/foo.md").then(() => {
        edited = true;
      });
      await sleep(300);
      expect(edited, "the edit waits behind the apply").toBe(false);
      expect(keyOf(side, A), "nothing published while refused").toBeNull();
      expect(rowOf(side, GONE), "nor retired").toBeDefined();
      plan.free();
      await within(edit);
      await within(side.scheduler.dormantListingSettled());
      await side.rest();
      expect(side.store.revisions.latest(side.worktreeId)?.number, "the edit's revision").toBe(
        latest + 1,
      );
    } finally {
      restore();
    }
    expect(dropped(log)).toEqual([]);
    expect(couldNot(side)).toEqual([]);
    applied(side, counts);
    expect(remote.wakes(), "no wake").toBe(0);
  });

  it("a wake meanwhile waits for it; the woken baseline then confirms the listing", async () => {
    const { side, listing, log, remote } = await listedAgain();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = refuseTransactions(side.store, plan, LOOKUP_COMMIT);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      const edit = side.edit("watch", "src/core.ts");
      await sleep(300);
      expect(keyOf(side, A), "nothing published while refused").toBeNull();
      plan.free();
      await within(edit);
      await within(side.scheduler.dormantListingSettled());
      await expect.poll(() => remote.wakes(), { timeout: 10_000 }).toBe(1);
      await side.rest();
    } finally {
      restore();
    }
    expect(dropped(log)).toEqual([]);
    expect(couldNot(side)).toEqual([]);
    expect(rowOf(side, GONE), "GONE retired").toBeUndefined();
    await expect.poll(() => side.current(B), { timeout: 20_000 }).toBe(true);
    await expect.poll(() => side.current(A), { timeout: 20_000 }).toBe(true);
  });

  it("a close during the retry ends it: nothing published, the scheduler closes", async () => {
    const { side, counts, listing } = await listedAgain();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = refuseTransactions(side.store, plan, LOOKUP_COMMIT);
    try {
      listing.release();
      await expect.poll(() => plan.refused(), { timeout: 10_000 }).toBeGreaterThan(0);
      await within(side.scheduler.close());
      await within(side.scheduler.dormantListingSettled());
      const refused = plan.refused();
      await sleep(400);
      expect(plan.refused(), "no try after the close").toBe(refused);
    } finally {
      restore();
    }
    expect(keyOf(side, A), "nothing published").toBeNull();
    expect(keyOf(side, B)).toBeNull();
    expect(rowOf(side, GONE), "nothing retired").toBeDefined();
    expect(side.current(A) || side.current(B)).toBe(false);
    expect(calls(counts), "no runner call").toEqual({});
  });
});
