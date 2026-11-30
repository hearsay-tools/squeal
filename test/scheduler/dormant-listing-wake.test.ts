import { describe, expect, it } from "vitest";
import type { Policy } from "../../src/core/types/policy.js";
import { type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";
import {
  A,
  B,
  dormantSide,
  FILES,
  fakeListing,
  keyedBefore,
  keyOf,
  UNIT,
} from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D14.4, D28.5 (row 026-67 repair): after a dormant listing is
 * applied, closures taken from the store are unproven and a file the lookup
 * left unknown says a code edit starts the remote. So until a woken baseline
 * ran, the wake hint treats the worktree as having no closure index: an
 * edit to any code file wakes, even one outside every closure. A docs edit
 * still wakes nothing. A worktree that only holds its own stored listing
 * (`deferredStart`), every file with a closure, keeps the rule it had.
 */

/** A code file no test reads, in no closure. */
const UNREAD = "src/unread.ts";

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

const repoOf = (): CatchUpRepo => catchUpRepo(FILES, ["docs/foo.md", UNREAD]);

/** A dormant worktree of `repo` whose listing was applied. */
async function listed(repo: CatchUpRepo) {
  const listing = fakeListing();
  const dormant = await dormantSide({
    repo,
    root: repo.other,
    listing: listing.call,
    policy: LOOKUP_ONLY,
  });
  await dormant.side.scheduler.dormantListingSettled();
  await dormant.side.rest();
  expect(listing.calls()).toBe(1);
  return dormant;
}

describe("the wake hint of a listed dormant worktree (spec 026 D14.4, D28.5)", {
  timeout: 60_000,
}, () => {
  it.each([
    ["an existing code file outside every closure", UNREAD, 1],
    ["a docs file", "docs/foo.md", 0],
  ])(
    "no stored closure in the clone: an edit to %s (%s) wakes it %i times",
    async (_, path, wakes) => {
      const { side, remote } = await listed(repoOf());
      expect(keyOf(side, A), "no closure: unkeyed").toBeNull();
      await side.edit("watch", path);
      await side.rest();
      expect(remote.wakes()).toBe(wakes);
    },
  );

  it.each([
    ["an existing code file outside every closure", UNREAD, 1],
    ["a docs file", "docs/foo.md", 0],
  ])(
    "every closure stored and every result a hit: an edit to %s (%s) wakes it %i times",
    async (_, path, wakes) => {
      const { repo } = await keyedBefore({ repo: repoOf() });
      const { side, remote } = await listed(repo);
      expect(side.current(A) && side.current(B), "listed and adopted").toBe(true);
      await side.edit("watch", path);
      await side.rest();
      expect(remote.wakes()).toBe(wakes);
    },
  );

  it.each([
    ["an existing code file outside every closure", UNREAD],
    ["a docs file", "docs/foo.md"],
  ])(
    "only its own stored listing, every closure there: an edit to %s (%s) leaves it dormant",
    async (_, path) => {
      const { repo } = await keyedBefore({ repo: repoOf() });
      const { side, remote } = await dormantSide({ repo, policy: LOOKUP_ONLY });
      await side.edit("watch", path);
      await side.rest();
      expect(remote.wakes()).toBe(0);
    },
  );
});
