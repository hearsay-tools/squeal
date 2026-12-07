import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, afterEach, describe, expect, it } from "vitest";
import { createPermitPool, type PoolLease } from "../../src/core/capacity/pool.js";
import { cancelOf } from "../../src/core/runner-host/remote/admission.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { until } from "../runner-host/remote/lane-fixture.js";
import {
  type CatchUpFile,
  type CatchUpOptions,
  type CatchUpRepo,
  type CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";

/*
 * Row 021-46 (spec 021 D18 as amended 2026-12-07, approved by the human):
 * a background tier whose every file goes to the remote
 * (`RunnerTraits.backgroundRunsRemotely`) starts without a permit of this
 * machine's pool, so a full local pool does not hold back work another
 * machine runs. Every way back to a run here waits for local permits first.
 *
 * The runner here stands for the remote lane at the scheduler's seam: its
 * traits say which files go there, and its run gives the permits away when
 * they all still do (`admitRun`) or takes them back first (`runHere`,
 * `runDirect`), as the lane does.
 */

const SLOTS = 4;
const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-backlog-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const closing: { close(): void }[] = [];
afterEach(() => {
  for (const item of closing.splice(0)) item.close();
});

const files = (...paths: string[]): CatchUpFile[] =>
  paths.map((path, i) => ({ path, ms: 10, imports: [`src/${i}.ts`] }));

/** Another process that holds every permit of the local pool until `release`. */
function holder(repo: CatchUpRepo): { release(): void } {
  const pool = createPermitPool({
    dir: repo.poolDir,
    owner: { pid: process.pid, worktreeId: `holder-${Math.random()}` },
    hostSlots: SLOTS,
    cores: null,
  });
  closing.push(pool);
  const lease: PoolLease | null = pool.acquire(SLOTS, "fast", 1, "checkpoint");
  if (lease?.grant !== SLOTS) throw new Error("the holder took no full grant");
  return { release: () => lease.release() };
}

interface Seen {
  readonly files: readonly string[];
  /** `away`: every file went there; `back`: the workers its wait for local permits took. */
  readonly how: "away" | { readonly back: number | null };
}

/** The lane at the scheduler's seam: `remote` says which files go there, read at each call. */
function remoteSeam(remote: (ref: TestFileRef) => boolean, seen: Seen[]) {
  return (runner: CatchUpRunner): RunnerAdapter => ({
    name: runner.name,
    adapterVersion: runner.adapterVersion,
    traits: { ...runner.traits, backgroundRunsRemotely: remote },
    invalidate: (paths) => runner.invalidate(paths),
    affected: (paths) => runner.affected(paths),
    closure: (file) => runner.closure(file),
    enumerate: (file) => runner.enumerate(file),
    testFiles: () => runner.testFiles(),
    environment: () => runner.environment(),
    releaseLane: (lane) => runner.releaseLane(lane),
    close: () => runner.close(),
    async run(testFiles, options) {
      const { permits, ...rest } = options;
      const paths = testFiles.map((f) => f.path);
      if (options.background === true && permits !== undefined && testFiles.every(remote)) {
        permits.away();
        seen.push({ files: paths, how: "away" });
        return runner.run(testFiles, rest);
      }
      const back = permits === undefined ? null : await permits.back(cancelOf(options));
      seen.push({ files: paths, how: { back } });
      return runner.run(testFiles, rest);
    },
  });
}

function side(
  repo: CatchUpRepo,
  list: readonly CatchUpFile[],
  wrap: (runner: CatchUpRunner) => RunnerAdapter,
  more: Partial<CatchUpOptions> = {},
) {
  return catchUpSide(repo, repo.main, {
    files: list,
    hostSlots: SLOTS,
    policy: RUN_MISSING,
    wrapRunner: wrap,
    ...more,
  });
}

/** node:test's shape: a backlog of one-file slots that no cancel stops. */
const NODE_TEST = { backlogSlot: () => 1, cancels: false, besideBacklog: () => true } as const;

describe("a background tier for the remote takes no local permit (row 021-46)", () => {
  it("a Vitest-shaped backlog tier starts at once while the local pool refuses everything", async () => {
    const list = files("test/a.test.ts", "test/b.test.ts", "test/c.test.ts");
    const repo = catchUpRepo(list);
    const hold = holder(repo);
    const seen: Seen[] = [];
    const s = side(
      repo,
      list,
      remoteSeam(() => true, seen),
    );
    await s.scheduler.start();
    await s.quiet();
    expect(seen.map((run) => run.how)).toEqual(["away"]);
    for (const { path } of list) expect(s.current(path)).toBe(true);
    hold.release();
  });

  it("node:test-shaped slots start at once, two in flight together, while the pool refuses everything", async () => {
    const list = files("t/a.test.mjs", "t/b.test.mjs", "t/c.test.mjs");
    const repo = catchUpRepo(list);
    const hold = holder(repo);
    const seen: Seen[] = [];
    const s = side(
      repo,
      list,
      remoteSeam(() => true, seen),
      { ...NODE_TEST, tierSize: 2 },
    );
    s.runner.hold();
    await s.scheduler.start();
    // Two slots of the lane (its `runner.tierSize`) are in flight at once with no local permit.
    await until(() => s.runner.active === 2);
    await sleep(50);
    expect(s.runner.active).toBe(2);
    s.runner.release();
    await s.quiet();
    expect(seen).toHaveLength(3);
    expect(seen.every((run) => run.how === "away")).toBe(true);
    for (const { path } of list) expect(s.current(path)).toBe(true);
    hold.release();
  });

  it("a tier with one file that stays here takes its local grant, and waits while the pool refuses", async () => {
    const list = files("test/a.test.ts", "test/local.test.ts");
    const repo = catchUpRepo(list);
    const hold = holder(repo);
    const seen: Seen[] = [];
    const s = side(
      repo,
      list,
      remoteSeam((ref) => ref.path !== "test/local.test.ts", seen),
    );
    await s.scheduler.start();
    await sleep(300);
    // The mixed tier asked the local pool, which refused it: nothing ran.
    expect(seen).toEqual([]);
    hold.release();
    await until(() => seen.length > 0, 10_000);
    await s.quiet();
    // Its grant came from the local pool, one worker per file: the run held them already.
    expect(seen.map((run) => run.how)).toEqual([{ back: 2 }]);
    for (const { path } of list) expect(s.current(path)).toBe(true);
  });

  it("a remote tier whose lane stopped sending there before its run waits for local permits", async () => {
    const list = files("test/a.test.ts", "test/b.test.ts");
    const repo = catchUpRepo(list);
    const hold = holder(repo);
    const seen: Seen[] = [];
    // A reload drops the remote lane between the tier's start and its run: the recheck at the
    // run's start (`workersAtStart`) is the first to hear of it.
    let dropped = false;
    const remote = () => {
      dropped ||= new Error().stack?.includes("workersAtStart") === true;
      return !dropped;
    };
    const s = side(repo, list, remoteSeam(remote, seen));
    await s.scheduler.start();
    await sleep(300);
    // Started without a local permit; its run waits for one while the holder keeps every permit.
    expect(seen).toEqual([]);
    expect(s.runner.runs).toHaveLength(0);
    hold.release();
    await until(() => seen.length > 0, 10_000);
    await s.quiet();
    const [only] = seen;
    expect(only?.how).not.toBe("away");
    expect(only !== undefined && only.how !== "away" && (only.how.back ?? 0) >= 1).toBe(true);
    for (const { path } of list) expect(s.current(path)).toBe(true);
  });
});
