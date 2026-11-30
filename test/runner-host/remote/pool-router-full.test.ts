import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { isRemoteOutageReason } from "../../../src/core/runner-host/remote/daemon-lane.js";
import {
  background,
  type Daemon,
  type DaemonSetup,
  daemonAt,
  fileOf,
  type StackRepo,
  stackRepo,
  until,
} from "./pool-router-fixture.js";

/*
 * Row 026-52, repair of D20.8: a later reach of the bound pool that finds
 * it full (its slot claim answered full) runs nothing here unless the
 * stack's `whenFull` is "local", whatever the pool's `whenLost`: under
 * "not-run" (and "wait" until row 026-54) the files stay not run, the
 * reason names the full pool, and a later reach claims again. An outage
 * of the bound pool with a free slot still goes by its `whenLost`.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pool-router-full-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** Its fake Agent37 instance's Node answers this process's version (`version-sensitive.txt`). */
const newRepo = () => stackRepo(scratch, process.version);

function must(d: Daemon | null): Daemon {
  expect(d).not.toBeNull();
  return d as Daemon;
}

/**
 * A worktree bound to a capped Agent37 pool (one lease, `whenLost:
 * "local"`) that ran there once, then let its machine and slot go at its
 * idle sleep.
 */
async function released(repo: StackRepo, whenFull: string, setup: DaemonSetup = {}) {
  repo.settings(
    { cloud: repo.agent37({ maxLeases: 1, whenLost: "local" }) },
    { stack: ["cloud"], whenFull },
  );
  const a = must(daemonAt(repo, repo.main, setup));
  const runner = a.wrap();
  a.remote.dormancy.wake();
  await until(() => a.pools.at(-1) === "cloud");
  await until(() => a.summaries.at(-1)?.includes(": awake;") === true);
  await runner.run([fileOf("vitest")], background());
  expect(a.ran).toEqual(["remote vitest"]);
  expect((await a.remote.sleepRemote()).kind).toBe("slept");
  expect(repo.slots()).toEqual([]);
  return { a, runner };
}

/** Another worktree's daemon that takes the pool's one lease. */
async function fill(repo: StackRepo): Promise<{ daemon: Daemon; root: string }> {
  const root = repo.worktree("w2");
  const daemon = must(daemonAt(repo, root));
  daemon.wrap();
  daemon.remote.dormancy.wake();
  await until(() => daemon.pools.at(-1) === "cloud");
  return { daemon, root };
}

describe("a full bound pool at a later reach (D20.8)", { timeout: 30_000 }, () => {
  it('runs nothing here under whenFull "not-run", names the full pool, and claims again later', async () => {
    const repo = await newRepo();
    const { a, runner } = await released(repo, "not-run");
    const b = await fill(repo);
    const report = await runner.run([fileOf("vitest")], background());
    expect(a.ran, "no run here, so no local runner host").toEqual(["remote vitest"]);
    expect(report.completedFiles).toEqual([]);
    expect(report.failure).toMatch(/pool cloud full 1\/1 \(whenFull "not-run"\); not run here$/);
    // The files heal once the lane is ready again (row 026-30's re-queue).
    expect(isRemoteOutageReason(report.failure ?? "")).toBe(true);
    expect(report.notRun).toStrictEqual({
      kind: "pool-full",
      remote: expect.any(String),
      pool: "cloud",
      counts: "1/1",
      whenFull: "not-run",
    });
    expect(repo.slots().map((s) => s.worktreeRoot)).toEqual([b.root]);

    b.daemon.remote.beginExit();
    await b.daemon.remote.release();
    await runner.run([fileOf("vitest")], background());
    expect(
      repo.slots().map((s) => s.worktreeRoot),
      "claimed again",
    ).toEqual([repo.main]);
  });

  it('runs the files here under whenFull "local"', async () => {
    const repo = await newRepo();
    const { a, runner } = await released(repo, "local");
    await fill(repo);
    const report = await runner.run([fileOf("vitest")], background());
    expect(a.ran).toEqual(["remote vitest", "here vitest"]);
    expect(report.completedFiles).toEqual([fileOf("vitest")]);
  });

  it('an unreachable machine with a free slot still runs here under whenLost "local"', async () => {
    const repo = await newRepo();
    let down = false;
    const { a, runner } = await released(repo, "not-run", { unreachable: () => down });
    down = true;
    const report = await runner.run([fileOf("vitest")], background());
    expect(a.ran).toEqual(["remote vitest", "here vitest"]);
    expect(report.completedFiles).toEqual([fileOf("vitest")]);
    expect(
      repo.slots().map((s) => s.worktreeRoot),
      "the slot is claimed",
    ).toEqual([repo.main]);
  });
});
