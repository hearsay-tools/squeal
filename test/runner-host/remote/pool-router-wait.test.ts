import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../../src/core/daemon/composite-runner.js";
import { healsOnLease } from "../../../src/core/not-run.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import { remoteDormant } from "../../../src/core/status/remote-status.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import {
  background,
  type Daemon,
  type DaemonSetup,
  DOWN,
  daemonAt,
  fileOf,
  lan,
  type StackRepo,
  stackRepo,
  until,
} from "./pool-router-fixture.js";

/*
 * Row 026-54 (spec 026 D21.3, D20.8, D20.10): `whenFull: "wait"`. A walk
 * that finds every pool full leaves the stack dormant, waiting for a lease,
 * with each pool's count in its summary; nothing waits inside a call. A
 * timer walks again once a pool shows room, and a walk it started that
 * binds calls `onBound`. An unavailable pool rests a minute. The exit
 * leaves no timer and no slot.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pool-router-wait-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** Its fake Agent37 instance's Node answers this process's version (`version-sensitive.txt`). */
const newRepo = () => stackRepo(scratch, process.version);

const RETRY_MS = 20;
const LOCAL_1 = { provider: "local", maxLeases: 1 };

function must(d: Daemon | null): Daemon {
  expect(d).not.toBeNull();
  return d as Daemon;
}

/** A daemon of another worktree bound to the first pool with room. */
async function holder(repo: StackRepo, name: string, pool: string): Promise<Daemon> {
  const d = must(daemonAt(repo, repo.worktree(name)));
  d.wrap();
  await d.remote.dormancy.wake();
  await until(() => d.pools.at(-1) === pool);
  return d;
}

async function exit(d: Daemon): Promise<void> {
  d.remote.beginExit();
  await d.remote.release();
}

/** The main worktree's daemon, its `onBound` calls counted. */
function waiter(repo: StackRepo, setup: DaemonSetup = {}) {
  let bound = 0;
  const d = must(
    daemonAt(repo, repo.main, { leaseRetryMs: RETRY_MS, ...setup, onBound: () => bound++ }),
  );
  return { d, bound: () => bound };
}

describe('whenFull "wait" (D21.3)', { timeout: 30_000 }, () => {
  it("every pool full: dormant with each pool's count, nothing waits, binds once a lease is free", async () => {
    const repo = await newRepo();
    repo.settings(
      { local: LOCAL_1, lan: lan("lan-box", { maxLeases: 1 }) },
      {
        stack: ["local", "lan"],
      },
    );
    const w2 = await holder(repo, "w2", "local");
    await holder(repo, "w3", "lan");
    const { d, bound } = waiter(repo);
    const runner = d.wrap();
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote(d.remote);
    const composite = createCompositeRunner([runner], [], gate);

    expect(gate.waitsForLease()).toBe(true);
    await gate.wakeRemote();
    const line = d.summaries.at(-1);
    expect(line).toBe("stack dormant: waiting for lease: local 1/1, lan 1/1");
    expect(remoteDormant(line)).toBe(true);
    expect(d.remote.dormancy.dormant()).toBe(true);
    expect(d.pools.at(-1)).toBe("");

    // Nothing waits for a lease: the gate answers keying calls, a run is not run at once.
    const started = Date.now();
    expect(await composite.testFiles()).toEqual([]);
    expect(await composite.environment()).toEqual([]);
    const report = await runner.run([fileOf("vitest")], background());
    expect(Date.now() - started).toBeLessThan(2_000);
    expect(report.completedFiles).toEqual([]);
    expect(report.notRun !== undefined && healsOnLease(report.notRun)).toBe(true);
    expect(report.notRun).toStrictEqual({
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 1/1, lan 1/1",
      waitsForLease: true,
      call: "run",
    });
    expect(d.ran, "no run here, so no local runner host").toEqual([]);
    expect(d.started, "no remote host").toEqual([]);
    expect(bound()).toBe(0);

    await exit(w2);
    await until(() => bound() === 1, 5_000);
    expect(d.pools.at(-1)).toBe("local");
    expect(d.summaries.at(-1)).toBe("pool local: runs are here (lease 1 of 1)");
    expect(repo.slots().map((s) => [s.pool, s.worktreeRoot])).toEqual(
      expect.arrayContaining([["local", repo.main]]),
    );
    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["here vitest"]);
  });

  it("an unreachable pool is not tried again within a minute", async () => {
    const repo = await newRepo();
    repo.settings({ down: lan(DOWN) }, { stack: ["down"] });
    let now = Date.now();
    const { d } = waiter(repo, { now: () => now });
    d.wrap();
    await d.remote.dormancy.wake();
    expect(d.summaries.at(-1)).toBe("stack dormant: waiting for lease: down unreachable");
    expect(d.started).toEqual([`${DOWN} vitest`]);

    // Neither the timer nor another wake tries it again within the minute.
    await sleep(RETRY_MS * 10);
    await d.remote.dormancy.wake();
    expect(d.started).toEqual([`${DOWN} vitest`]);
    expect(d.summaries.at(-1)).toBe("stack dormant: waiting for lease: down unreachable");

    now += 60_000;
    await until(() => d.started.length === 2, 5_000);
  });

  it("an exit during the wait leaves no timer and no slot", async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"] });
    const w2 = await holder(repo, "w2", "local");
    const { d, bound } = waiter(repo);
    d.wrap();
    await d.remote.dormancy.wake();
    expect(d.summaries.at(-1)).toBe("stack dormant: waiting for lease: local 1/1");
    await exit(d);
    await exit(w2);
    await sleep(RETRY_MS * 10);
    expect(bound()).toBe(0);
    expect(repo.slots(), "no slot record").toEqual([]);
  });

  it('"not-run" keeps no timer: a freed lease binds nothing until the next wake', async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"], whenFull: "not-run" });
    const w2 = await holder(repo, "w2", "local");
    const { d, bound } = waiter(repo);
    d.wrap();
    await d.remote.dormancy.wake();
    expect(d.summaries.at(-1)).toMatch(/^stack dormant: no pool free \(local full 1\/1\)/);
    await exit(w2);
    await sleep(RETRY_MS * 10);
    expect(bound()).toBe(0);
    expect(repo.slots()).toEqual([]);
    await d.remote.dormancy.wake();
    expect(d.pools.at(-1)).toBe("local");
  });

  it("a bound Agent37 pool full at a later reach leaves the files waiting and claims the slot once free (D20.8)", async () => {
    const repo = await newRepo();
    repo.settings(
      { cloud: repo.agent37({ maxLeases: 1, whenLost: "local" }) },
      { stack: ["cloud"] },
    );
    const { d, bound } = waiter(repo);
    const runner = d.wrap();
    await d.remote.dormancy.wake();
    await until(() => d.summaries.at(-1)?.includes(": awake;") === true);
    await runner.run([fileOf("vitest")], background());
    expect((await d.remote.sleepRemote()).kind).toBe("slept");
    expect(repo.slots()).toEqual([]);
    const w2 = await holder(repo, "w2", "cloud");

    const report = await runner.run([fileOf("vitest")], background());
    expect(d.ran, "not run here whatever its whenLost").toEqual(["remote vitest"]);
    expect(report.failure).toMatch(/pool cloud full 1\/1, waiting for lease \(whenFull "wait"\)/);
    expect(report.notRun !== undefined && healsOnLease(report.notRun)).toBe(true);
    expect(report.notRun).toStrictEqual({
      kind: "pool-full",
      remote: expect.any(String),
      pool: "cloud",
      counts: "1/1",
      whenFull: "wait",
    });
    expect(bound()).toBe(0);

    await exit(w2);
    await until(() => bound() === 1, 5_000);
    expect(repo.slots().map((s) => s.worktreeRoot)).toEqual([repo.main]);
    // They run as any reach after an idle release: here under whenLost "local" while it connects.
    const again = await runner.run([fileOf("vitest")], background());
    expect(again.completedFiles).toEqual([fileOf("vitest")]);
  });

  it("review 0.1.673 N1: a walk in flight is no bind: keying calls during it are shut and none fails", async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"] });
    await holder(repo, "w2", "local");
    const { d } = waiter(repo);
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote(d.remote);
    const composite = createCompositeRunner([d.wrap()], [], gate);
    const first = gate.wakeRemote();
    // Another wake and the keying calls of a revision, while the walk claims its slot.
    expect(gate.remoteDormant(), "the walk in flight is not a bind").toBe(true);
    const calls = await Promise.allSettled([
      composite.environment(),
      composite.testFiles(),
      gate.wakeRemote(),
      first,
    ]);
    expect(calls.map((c) => c.status)).toEqual([
      "fulfilled",
      "fulfilled",
      "fulfilled",
      "fulfilled",
    ]);
    expect(gate.remoteDormant()).toBe(true);
    expect(gate.remoteUnbound()).toBe("stack dormant: waiting for lease: local 1/1");
    expect(d.summaries.at(-1)).toBe("stack dormant: waiting for lease: local 1/1");
  });
});
