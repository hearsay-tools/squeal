import { expect, it } from "vitest";
import type { Policy } from "../../src/core/types/policy.js";
import type { RunnerPackages } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import type { CatchUpRepo, CatchUpRunner } from "./catch-up-fixture.js";
import { calls, dormantSide, fakeListing, keyOf, listingOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";
import { touchSame } from "./start-touch-fixture.js";
import {
  FILES,
  installGraph,
  packagesIn,
  packagesRepo,
  SRC,
  setImports,
  T,
} from "./stored-packages-fixture.js";

/*
 * Row 025-59 (spec 025 D22): the dormant start (spec 026 D28.3,
 * `dormantLookup`) keys a stored list with no runner call. With its walk's
 * packages it keys a per-file-keyed test file as that walk did, so the file
 * reads current instead of staying unknown until the wake
 * (`research/start-recheck-misses.md`, series f). A list whose packages
 * another branch's walk wrote misses there, and the file stays unknown.
 */

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

const NO_PACKAGES: RunnerPackages = { imports: [], builtins: [] };

/** The fake runner with an environment that imports no package, and walks that read `SRC` at `root`. */
const withPackages = (root: string) => (runner: CatchUpRunner) => {
  const env = runner.environment.bind(runner);
  runner.environment = async () => (await env()).map((e) => ({ ...e, packages: NO_PACKAGES }));
  runner.closure = async (testFile) => ({
    testFile,
    paths: [T, SRC],
    packages: { imports: packagesIn(root), builtins: [] },
  });
};

/** An earlier daemon of `root`, run in full; `T`'s key. */
async function ranBefore(repo: CatchUpRepo, root: string): Promise<string | null> {
  const first = await dormantSide({
    repo,
    root,
    dormant: false,
    files: FILES,
    runner: withPackages(root),
  });
  await first.side.scheduler.requestFullSuite();
  await expect.poll(() => first.side.current(T), { timeout: 20_000 }).toBe(true);
  await first.side.rest();
  const key = keyOf(first.side, T);
  await first.side.scheduler.close();
  return key;
}

/** The main worktree's dormant start, its listing's environments as the runner's. */
async function dormantMain(repo: CatchUpRepo) {
  const listing = fakeListing(async () => {
    const plain = await listingOf(FILES);
    return {
      ...plain,
      environments: plain.environments.map((e) => ({ ...e, packages: NO_PACKAGES })),
    };
  });
  const a = await dormantSide({
    repo,
    root: repo.main,
    listing: listing.call,
    policy: LOOKUP_ONLY,
    files: FILES,
    runner: withPackages(repo.main),
  });
  await a.side.scheduler.dormantListingSettled();
  await a.side.rest();
  return a;
}

it("a dormant start keys a per-file-keyed stored list as its walk did: current, no runner walk", {
  timeout: 120_000,
}, async () => {
  const repo = packagesRepo();
  const key = await ranBefore(repo, repo.main);
  expect(key).not.toBeNull();
  const a = await dormantMain(repo);
  expect({
    key: keyOf(a.side, T),
    current: a.side.current(T),
    closures: calls(a.counts).closure ?? 0,
  }).toEqual({ key, current: true, closures: 0 });
});

it("a dormant start over another branch's packages misses, and the file stays unknown", {
  timeout: 120_000,
}, async () => {
  const repo = packagesRepo();
  const ours = await ranBefore(repo, repo.main);
  setImports(repo.other, "ext2");
  const theirs = await ranBefore(repo, repo.other);
  expect(theirs).not.toBe(ours);
  const a = await dormantMain(repo);
  expect(keyOf(a.side, T)).not.toBe(ours);
  expect(a.side.current(T)).toBe(false);
  expect(calls(a.counts).closure ?? 0).toBe(0);
});

it("B1: a dormant start over another worktree's packages for other bytes reads nothing current", {
  timeout: 120_000,
}, async () => {
  // Review 025-w17 B1: the other worktree's `ext` alone resolves as main's `ext` and `ext2` did.
  const repo = packagesRepo();
  for (const root of [repo.main, repo.other]) installGraph(root);
  // Committed, so the dormant start sees no edit to wake the runner for.
  setImports(repo.main, "ext", "ext2");
  git(repo.main, ["commit", "-qam", "imports ext and ext2"]);
  const ours = await ranBefore(repo, repo.main);
  setImports(repo.other, "ext");
  await ranBefore(repo, repo.other);
  // Main's direct `ext2` moves; `ext` keeps `ext2@1`, so only the borrowed imports miss it.
  installGraph(repo.main, true);
  const a = await dormantMain(repo);
  expect(keyOf(a.side, T)).not.toBe(ours);
  expect(a.side.current(T)).toBe(false);
  expect(calls(a.counts).closure ?? 0).toBe(0);
});

it("row 025-65: a dormant start over a list naming a path touched while no daemon ran reads it unknown", {
  timeout: 120_000,
}, async () => {
  const repo = packagesRepo();
  const key = await ranBefore(repo, repo.main);
  expect(key).not.toBeNull();
  // The same bytes written again: a walk before the stat moved may have read others.
  touchSame(repo.main, SRC);
  const a = await dormantMain(repo);
  expect({ key: keyOf(a.side, T), current: a.side.current(T) }).toEqual({
    key: null,
    current: false,
  });
  expect(calls(a.counts).closure ?? 0).toBe(0);
});
