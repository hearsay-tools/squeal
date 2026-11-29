import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import { remoteDormant } from "../../../src/core/status/remote-status.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import {
  background,
  type Daemon,
  DOWN,
  daemonAt,
  fileOf,
  lan,
  REFUSED,
  stackRepo,
  until,
} from "./pool-router-fixture.js";

/*
 * Row 026-52 (spec 026 D20.2 to D20.5, D20.9, D23.1): the pool router's
 * walk. A stacked entry holds nothing until a wake, then binds to the
 * first pool of its stack with a free lease whose first connect is ready
 * or refused, passing full, ineligible and unreachable pools, and names
 * the pool and the pools it passed.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pool-router-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** Its fake Agent37 instance's Node answers this process's version (`version-sensitive.txt`). */
const newRepo = () => stackRepo(scratch, process.version);

const LOCAL_1 = { provider: "local", maxLeases: 1 };

function must(d: Daemon | null): Daemon {
  expect(d).not.toBeNull();
  return d as Daemon;
}

describe("the pool router's walk (D20)", { timeout: 30_000 }, () => {
  it("holds no lease, calls no provider and stays dormant until a wake", async () => {
    const repo = await newRepo();
    repo.settings(
      { local: LOCAL_1, cloud: repo.agent37({ maxLeases: 2 }) },
      { stack: ["local", "cloud"] },
    );
    const d = must(daemonAt(repo, repo.main));
    const runner = d.wrap();
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote(d.remote);
    const composite = createCompositeRunner([runner], [], gate);
    // A docs edit's invalidation and a status read's listing reach the gate, not a pool.
    await composite.invalidate([{ path: "docs/a.md", kind: "change" }]);
    await composite.testFiles();
    await sleep(200);
    expect(d.remote.dormancy.dormant()).toBe(true);
    expect(repo.slots(), "no slot record").toEqual([]);
    expect(repo.api.calls, "no provider call").toEqual([]);
    expect(d.started, "no remote host").toEqual([]);
    expect(d.summaries.at(-1)).toBe(
      "stack dormant: starts on first code edit or squeal run (local, cloud)",
    );
    expect(remoteDormant(d.summaries.at(-1))).toBe(true);
  });

  it("binds local for the first worktree and the next pool after its connect for the second", async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1, lan: lan("lan-box") }, { stack: ["local", "lan"] });
    const first = must(daemonAt(repo, repo.main));
    const one = first.wrap();
    first.remote.dormancy.wake();
    await one.run([fileOf("vitest")], background());
    expect(first.ran).toEqual(["here vitest"]);
    expect(repo.slots().map((s) => [s.pool, s.slotIndex])).toEqual([["local", 0]]);
    expect(first.summaries.at(-1)).toBe("pool local: runs are here (lease 1 of 1)");
    expect(first.pools.at(-1)).toBe("local");
    expect(remoteDormant(first.summaries.at(-1))).toBe(false);
    // D20.9: bound to `local`, there is no remote lane to sleep.
    const slept = await first.remote.sleepRemote();
    expect(slept.kind).toBe("none");
    expect(slept.kind === "none" && slept.reason).toMatch(/^no remote lane: /);

    const second = must(daemonAt(repo, repo.worktree("w2")));
    const two = second.wrap();
    second.remote.dormancy.wake();
    await two.run([fileOf("vitest")], background());
    expect(second.ran).toEqual(["remote vitest"]);
    expect(second.started).toEqual(["lan-box vitest"]);
    expect(second.pools.at(-1)).toBe("lan");
    expect(second.summaries.at(-1)).toMatch(
      /^pool lan: ssh lan-box: awake; .* \(passed local full 1\/1\)$/,
    );
    // An uncapped pool writes no slot record.
    expect(repo.slots().map((s) => s.pool)).toEqual(["local"]);
  });

  it("passes an unreachable pool and an Agent37 pool answering 503, each losing its slot", async () => {
    const repo = await newRepo();
    repo.settings(
      {
        down: lan(DOWN, { maxLeases: 2 }),
        busy: repo.agent37({ maxLeases: 2 }, true),
        lan: lan("lan-box", { maxLeases: 2 }),
      },
      { stack: ["down", "busy", "lan"] },
    );
    const d = must(daemonAt(repo, repo.main));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["remote vitest"]);
    expect(repo.down.calls.length, "the 503 API was asked").toBeGreaterThan(0);
    expect(repo.slots().map((s) => s.pool)).toEqual(["lan"]);
    expect(d.pools.at(-1)).toBe("lan");
    expect(d.summaries.at(-1)).toMatch(
      /^pool lan: ssh lan-box: awake; .* \(passed down unreachable \(.*No route to host.*\); busy unreachable \(.*\)\)$/,
    );
  });

  it("binds a pool whose connect is refused, names the refusal and does not spill", async () => {
    const repo = await newRepo();
    repo.settings(
      { bad: lan(REFUSED, { maxLeases: 1, whenLost: "not-run" }), lan: lan("lan-box") },
      { stack: ["bad", "lan"] },
    );
    const d = must(daemonAt(repo, repo.main));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    const report = await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual([]);
    expect(report.failure).toMatch(/refused \(remote\.setup failed: exit 1\)/);
    expect(d.started).toEqual([`${REFUSED} vitest`]);
    expect(d.pools.at(-1)).toBe("bad");
    expect(d.summaries.at(-1)).toMatch(
      /^pool bad: ssh lan-refused: refused \(remote\.setup failed/,
    );
    expect(repo.slots().map((s) => s.pool)).toEqual(["bad"]);
  });

  it('runs no file here during the walk, under a pool\'s whenLost "local"', async () => {
    const repo = await newRepo();
    repo.settings(
      { down: lan(DOWN, { whenLost: "local" }), lan: lan("lan-box", { whenLost: "local" }) },
      { stack: ["down", "lan"] },
    );
    const d = must(daemonAt(repo, repo.main, { connectMs: 300 }));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    // Review 0.1.673 N1: under whenFull "wait" the walk in flight is no bind; the runner's calls wait for it.
    expect(d.remote.dormancy.dormant()).toBe(true);
    const [files, report] = await Promise.all([
      runner.testFiles(),
      runner.run([fileOf("vitest")], background()),
    ]);
    expect(files).toEqual([fileOf("vitest")]);
    expect(report.completedFiles).toEqual([fileOf("vitest")]);
    expect(d.ran).toEqual(["remote vitest"]);
  });

  it("passes a pool that lacks a runner the policy uses", async () => {
    const repo = await newRepo();
    const policy: Policy = {
      ...DEFAULT_POLICY,
      nodeTest: [{ name: "unit", argv: [], env: {}, include: ["test/**/*.test.ts"] }],
    };
    repo.settings(
      { vitestOnly: lan("lan-a", { runners: ["vitest"] }), lan: lan("lan-box") },
      { stack: ["vitestOnly", "lan"] },
    );
    const d = must(daemonAt(repo, repo.main, { policy }));
    const runner = d.wrap("node-test");
    d.remote.dormancy.wake();
    await runner.run([fileOf("node-test")], background());
    expect(d.ran).toEqual(["remote node-test"]);
    expect(d.started).toEqual(["lan-box node-test"]);
    expect(d.summaries.at(-1)).toMatch(/\(passed vitestOnly lacks node-test\)$/);
  });

  it('binds at the start under start: "eager"', async () => {
    const repo = await newRepo();
    repo.settings({ lan: lan("lan-box", { maxLeases: 1 }) }, { stack: ["lan"], start: "eager" });
    const d = must(daemonAt(repo, repo.main));
    d.wrap();
    await until(() => d.pools.at(-1) === "lan");
    expect(d.remote.dormancy.dormant(), "bound").toBe(false);
    expect(d.started).toEqual(["lan-box vitest"]);
    expect(repo.slots().map((s) => s.pool)).toEqual(["lan"]);
  });

  it("is no remote when the repository forbids remote lanes: runs here, no slot", async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"], start: "eager" });
    const policy: Policy = {
      ...DEFAULT_POLICY,
      remote: { ...DEFAULT_POLICY.remote, allowed: false },
    };
    expect(daemonAt(repo, repo.main, { policy })).toBeNull();
    await sleep(50);
    expect(repo.slots()).toEqual([]);
  });
});
