import { existsSync, mkdirSync, renameSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckId } from "../../src/core/types/check.js";
import type { DormantListingCall } from "../../src/core/types/dormant-listing.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  type CatchUpSide,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { keyOf, pendingOf } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Issues 117 and 348 (row 011-485): a dormant worktree's start keys the
 * files the last daemon stored (`deferredStart`) and adopts their results
 * by the local listing (`dormantLookup`). A fast-forward then moves a test
 * file on disk, and the edit wakes the remote. The woken `baseline()`
 * lists the new path only: the old path is retired (its known states, its
 * key row, its queue entry) and never runs, so no `PASS -> FAIL` stands on
 * a file that is gone, and the new path runs.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const MOVED = "test/moved/a.test.ts";
/** A test file neither on disk nor in git that a runner listed once (issue 117's retained inventory). */
const GHOST = "test/ghost.test.ts";
const ALL: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
  { path: MOVED, ms: 10, imports: ["src/core.ts"] },
  { path: GHOST, ms: 10, imports: ["src/core.ts"] },
];
const ON_START: readonly CatchUpFile[] = ALL.filter((f) => f.path !== MOVED && f.path !== GHOST);
const UNIT = { name: "unit", runner: "vitest", at: "edit" } as const;
const check = (path: string): CheckId => ({
  kind: "test",
  project: "",
  testPath: path,
  fullName: "runs",
});

/**
 * The daemon's `vitest` member over `runner`: it lists the files on disk
 * under `root`, `GHOST` too when `ghost`, and a run of a file gone from
 * disk fails, as Vitest's `ERR_MODULE_NOT_FOUND` does.
 */
function onDisk(runner: CatchUpRunner, root: string, ghost: boolean): RunnerAdapter {
  runner.beforeRun = (files) => {
    for (const file of files) {
      if (existsSync(join(root, file.path))) runner.failing.delete(file.path);
      else runner.failing.add(file.path);
    }
  };
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      if (key === "testFiles") {
        return async () =>
          (await target.testFiles()).filter(
            (ref) => existsSync(join(root, ref.path)) || (ghost && ref.path === GHOST),
          );
      }
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => value.apply(target, args) as unknown;
    },
  }) as RunnerAdapter;
}

/** A remote's dormancy, its wakes counted. */
function fakeDormancy() {
  let woken = false;
  let wakes = 0;
  return {
    dormancy: {
      dormant: () => !woken,
      wake: () => {
        if (woken) return;
        woken = true;
        wakes++;
      },
    },
    wakes: () => wakes,
  };
}

interface SideOptions {
  readonly dormant: boolean;
  readonly listing?: DormantListingCall;
  /** The runner lists `GHOST`. */
  readonly ghost?: boolean;
}

async function side(repo: CatchUpRepo, options: SideOptions) {
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [UNIT] }),
    baseline: { onStart: "lookup-only" },
  };
  const gate = new RunnerGate(() => policy);
  const remote = fakeDormancy();
  if (options.dormant) gate.attachRemote(remote);
  const runner = new CatchUpRunner(ALL);
  const s = catchUpSide(repo, repo.main, {
    files: ALL,
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner([onDisk(runner, repo.main, options.ghost === true)], [], gate),
    scheduler: {
      runnerGate: gate,
      ...(options.listing === undefined ? {} : { dormantListing: options.listing }),
    },
  });
  await s.scheduler.start();
  await s.rest();
  return { side: s, runner, remote };
}

/** What the local listing answers: the files on disk under `root` now. */
const listingAt =
  (root: string): DormantListingCall =>
  async () => {
    const runner = new CatchUpRunner(ALL.filter((f) => existsSync(join(root, f.path))));
    return {
      environments: await runner.environment(),
      testFiles: await runner.testFiles(),
      omitted: 0,
    };
  };

/** A worktree whose last daemon ran `A` and `B`, both passing; `ghost`: it listed `GHOST` too. */
async function keyedBefore(ghost = false): Promise<CatchUpRepo> {
  const repo = catchUpRepo(ON_START, ["docs/foo.md"]);
  const first = await side(repo, { dormant: false, ghost });
  await first.side.scheduler.requestFullSuite();
  await expect
    .poll(() => first.side.current(A) && first.side.current(B), { timeout: 20_000 })
    .toBe(true);
  await first.side.rest();
  if (ghost) {
    const rows = first.side.store.testFileKeys.list(first.side.worktreeId);
    expect(
      rows.some((row) => row.testFile.path === GHOST),
      "the ghost's row",
    ).toBe(true);
  }
  await first.side.scheduler.close();
  return repo;
}

/** Moves `from` to `to` on disk and hands the scheduler the batch a watcher sees. */
async function move(s: CatchUpSide, from: string, to: string): Promise<void> {
  mkdirSync(join(s.root, to, ".."), { recursive: true });
  renameSync(join(s.root, from), join(s.root, to));
  const paths = await statCandidates([from, to], createFsHasher(s.root, "sha1"));
  await s.scheduler.handleBatch({ trigger: "watch", paths });
}

const ran = (runner: CatchUpRunner) =>
  runner.runs.flatMap((run) => run.files.map((file) => file.path));

const states = (s: CatchUpSide, path: string) =>
  s.store.knownStates.list(s.worktreeId).filter((state) => state.check.testPath === path);

describe("a dormant start, then a move of a test file, then the wake (issues 117, 348)", {
  timeout: 60_000,
}, () => {
  for (const listed of [true, false]) {
    it(`retires the moved old path and runs the new one${listed ? ", the listing applied" : ""}`, async () => {
      const repo = await keyedBefore();
      const {
        side: s,
        runner,
        remote,
      } = await side(repo, {
        dormant: true,
        ...(listed ? { listing: listingAt(repo.main) } : {}),
      });
      await s.scheduler.dormantListingSettled();
      await s.rest();
      expect(remote.wakes(), "dormant at start").toBe(0);
      if (listed) expect(s.current(A), "the listing adopted A's pass").toBe(true);
      expect(states(s, A).length, "A's known pass").toBeGreaterThan(0);

      // A fast-forward moves A; its edit wakes the remote.
      await move(s, A, MOVED);
      await expect.poll(() => s.current(MOVED), { timeout: 20_000 }).toBe(true);
      await s.rest();

      expect(remote.wakes()).toBe(1);
      expect(ran(runner), "only the new path ran").toEqual([MOVED]);
      expect(states(s, A), "A's known states retired").toEqual([]);
      expect(keyOf(s, A), "A's key row").toBeNull();
      expect(
        s.store.testFileKeys.list(s.worktreeId).some((row) => row.testFile.path === A),
        "A has no row",
      ).toBe(false);
      expect(pendingOf(s), "nothing queued").toEqual([]);
      const flips = s.store.transitions
        .history(s.worktreeId, check(A))
        .filter((t) => t.to === "fail");
      expect(flips, "no PASS -> FAIL on the gone path").toEqual([]);
      expect(
        s.store.knownStates.list(s.worktreeId).filter((state) => state.outcome === "fail"),
        "no failure",
      ).toEqual([]);
    });
  }

  it("the dormant listing retires a stored file gone from disk, the remote still dormant", async () => {
    const repo = await keyedBefore(true);
    const {
      side: s,
      runner,
      remote,
    } = await side(repo, {
      dormant: true,
      listing: listingAt(repo.main),
    });
    await s.scheduler.dormantListingSettled();
    await s.rest();
    expect(remote.wakes(), "still dormant").toBe(0);
    expect(s.current(A) && s.current(B), "A and B adopted").toBe(true);
    expect(states(s, GHOST), "the ghost's known states retired").toEqual([]);
    expect(
      s.store.testFileKeys.list(s.worktreeId).some((row) => row.testFile.path === GHOST),
      "the ghost has no row",
    ).toBe(false);
    expect(ran(runner), "nothing ran").toEqual([]);
  });
});
