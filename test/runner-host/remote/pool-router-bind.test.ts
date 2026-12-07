import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, describe, expect, it } from "vitest";
import type { RemoteLaneRunner } from "../../../src/core/runner-host/remote/lane.js";
import { remoteDormant } from "../../../src/core/status/remote-status.js";
import {
  background,
  type Daemon,
  daemonAt,
  fileOf,
  lan,
  type StackRepo,
  stackRepo,
  until,
} from "./pool-router-fixture.js";

/*
 * Row 026-52 (spec 026 D20.6 to D20.10, D21.1, D21.2): what the router
 * does around its bind: `whenFull` when no pool binds, runners wrapped
 * before and after the bind, the slot's heartbeat, the idle release of a
 * capped shareable pool, and the daemon's exit during and after a walk.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pool-router-bind-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** Its fake Agent37 instance's Node answers this process's version (`version-sensitive.txt`). */
const newRepo = () => stackRepo(scratch, process.version);

const LOCAL_1 = { provider: "local", maxLeases: 1 };

function must(d: Daemon | null): Daemon {
  expect(d).not.toBeNull();
  return d as Daemon;
}

/** A first worktree's daemon bound to `local`, so the pool is full for the next. */
async function holdLocal(repo: StackRepo): Promise<Daemon> {
  const first = must(daemonAt(repo, repo.main));
  first.wrap();
  first.remote.dormancy.wake();
  await until(() => first.pools.at(-1) === "local");
  return first;
}

describe("whenFull when every pool is full (D21)", { timeout: 30_000 }, () => {
  it('"local" runs here with no slot', async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"], whenFull: "local" });
    await holdLocal(repo);
    const d = must(daemonAt(repo, repo.worktree("w2")));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["here vitest"]);
    expect(repo.slots().map((s) => s.worktreeRoot)).toEqual([repo.main]);
    expect(d.summaries.at(-1)).toBe(
      'stack: runs are here, no pool free (local full 1/1; whenFull "local")',
    );
    expect(remoteDormant(d.summaries.at(-1))).toBe(false);
    expect(d.remote.dormancy.dormant()).toBe(false);
  });

  it('"not-run" leaves the files not run naming each pool, and a later wake walks again', async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"], whenFull: "not-run" });
    const first = await holdLocal(repo);
    const d = must(daemonAt(repo, repo.worktree("w2")));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    const report = await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual([]);
    expect(report.completedFiles).toEqual([]);
    expect(report.failure).toMatch(/no pool free \(local full 1\/1\)/);
    expect(d.remote.dormancy.dormant()).toBe(true);
    expect(remoteDormant(d.summaries.at(-1))).toBe(true);
    expect(d.pools.at(-1) ?? "").toBe("");

    await first.remote.release();
    d.remote.dormancy.wake();
    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["here vitest"]);
    expect(d.pools.at(-1)).toBe("local");
  });
});

describe("runners wrapped before and after the bind (D20.7)", { timeout: 30_000 }, () => {
  it("both run on the bound pool, and a synchronous member switches at the bind", async () => {
    const repo = await newRepo();
    // A lane connecting after the bind waits for it under "not-run" (Slice 1 rules after the bind).
    repo.settings(
      { lan: lan("lan-box", { maxLeases: 1, whenLost: "not-run" }) },
      { stack: ["lan"] },
    );
    const d = must(daemonAt(repo, repo.main));
    const before = d.wrap() as RemoteLaneRunner;
    const capturedTraits = before.traits;
    expect(before.name).toBe("vitest");
    expect((before as Partial<RemoteLaneRunner>).report, "local's members before").toBeUndefined();
    expect(capturedTraits.backgroundRunsRemotely(fileOf("vitest"))).toBe(false);
    expect(capturedTraits.remoteGrant(fileOf("vitest"))).toBeNull();
    d.remote.dormancy.wake();
    await until(() => d.pools.at(-1) === "lan");
    expect(before.report().state).toBe("ready");
    expect(capturedTraits.backgroundRunsRemotely(fileOf("vitest"))).toBe(true);
    const after = d.wrap("node-test");
    await before.run([fileOf("vitest")], background());
    await after.run([fileOf("node-test")], background());
    expect(d.ran).toEqual(["remote vitest", "remote node-test"]);
    expect(d.started).toEqual(["lan-box vitest", "lan-box node-test"]);
  });
});

describe("the slot around the bind (D19.5, D19.6, D20.8, D20.10)", { timeout: 30_000 }, () => {
  it("an exit during the walk aborts it and leaves no slot record", async () => {
    const repo = await newRepo();
    repo.settings({ lan: lan("lan-box", { maxLeases: 1 }) }, { stack: ["lan"] });
    const d = must(daemonAt(repo, repo.main, { connectMs: 2_000 }));
    d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.started.length === 1);
    expect(repo.slots()).toHaveLength(1);
    d.remote.beginExit();
    await d.remote.release();
    expect(repo.slots()).toEqual([]);
    expect(d.pools.filter((p) => p !== "")).toEqual([]);
  });

  it("an exit after the bind removes the slot", async () => {
    const repo = await newRepo();
    repo.settings({ lan: lan("lan-box", { maxLeases: 1 }) }, { stack: ["lan"] });
    const d = must(daemonAt(repo, repo.main));
    d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.pools.at(-1) === "lan");
    expect(repo.slots()).toHaveLength(1);
    d.remote.beginExit();
    await d.remote.release();
    expect(repo.slots()).toEqual([]);
  });

  it("renews a slot held alone at each heartbeat", async () => {
    const repo = await newRepo();
    repo.settings({ local: LOCAL_1 }, { stack: ["local"] });
    let t = Date.now();
    const d = must(daemonAt(repo, repo.main, { heartbeatMs: 50, now: () => ++t }));
    d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.pools.at(-1) === "local");
    const seen = repo.slots()[0]?.lease?.leaseSeenAt ?? 0;
    await until(() => (repo.slots()[0]?.lease?.leaseSeenAt ?? 0) > seen);
  });

  it("a capped Agent37 pool renews slot and lease in one write, lets both go at the idle sleep and claims both again", async () => {
    const repo = await newRepo();
    repo.settings(
      { cloud: repo.agent37({ maxLeases: 2, whenLost: "not-run" }) },
      { stack: ["cloud"] },
    );
    let t = Date.now();
    const d = must(daemonAt(repo, repo.main, { heartbeatMs: 50, now: () => ++t }));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["remote vitest"]);
    const leased = () => repo.machines()[0]?.lease?.leaseSeenAt ?? 0;
    const first = leased();
    await until(() => leased() > first);
    // One edit a heartbeat: at every look, the slot's heartbeat is the machine lease's, to the
    // millisecond of a clock that never repeats, so no other edit renews the slot.
    await until(() => repo.slots()[0]?.lease?.leaseSeenAt === leased());
    const differing: number[] = [];
    for (let i = 0; i < 60; i++) {
      await sleep(10);
      const slot = repo.slots()[0]?.lease?.leaseSeenAt;
      if (slot !== leased()) differing.push(i);
    }
    expect(differing).toEqual([]);

    const slept = await d.remote.sleepRemote();
    expect(slept.kind).toBe("slept");
    expect(repo.slots(), "the slot went with the lease").toEqual([]);
    expect(repo.machines()[0]?.lease).toBeNull();

    await runner.run([fileOf("vitest")], background());
    expect(d.ran).toEqual(["remote vitest", "remote vitest"]);
    expect(repo.slots().map((s) => s.pool)).toEqual(["cloud"]);
    expect(repo.machines()[0]?.lease?.worktreeRoot).toBe(repo.main);
  });

  it('a full pool at a later reach goes by whenFull: "local" runs here (D20.8)', async () => {
    const repo = await newRepo();
    repo.settings(
      { cloud: repo.agent37({ maxLeases: 1, whenLost: "not-run" }) },
      { stack: ["cloud"], whenFull: "local" },
    );
    const a = must(daemonAt(repo, repo.main));
    const runner = a.wrap();
    a.remote.dormancy.wake();
    await runner.run([fileOf("vitest")], background());
    expect((await a.remote.sleepRemote()).kind).toBe("slept");
    // Another worktree takes the pool's one lease while this one's machine sleeps.
    const w2 = repo.worktree("w2");
    const b = must(daemonAt(repo, w2));
    b.wrap();
    b.remote.dormancy.wake();
    await until(() => b.pools.at(-1) === "cloud");
    const report = await runner.run([fileOf("vitest")], background());
    expect(a.ran).toEqual(["remote vitest", "here vitest"]);
    expect(report.completedFiles).toEqual([fileOf("vitest")]);
    expect(repo.slots().map((slot) => slot.worktreeRoot)).toEqual([w2]);
    expect(a.pools.at(-1), "still bound to its pool").toBe("cloud");
  });
});
