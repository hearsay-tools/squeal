import { mkdtempSync, realpathSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, describe, expect, it } from "vitest";
import {
  changeMachinesSoon,
  machinesPath,
} from "../../../src/core/runner-host/remote/machines-store.js";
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
 * Row 026-52, review 0.1.672. B1 (D18.6): every named pool's cap is read
 * at each claim, so a daemon that loaded a pool with no cap honours one
 * added since: a walk passes the pool when full, and a later reach of the
 * bound pool neither runs there nor makes a second machine. B2 (D20.10): a
 * slot heartbeat or claim in flight at the exit never leaves a slot record
 * after the release.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pool-router-live-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** Its fake Agent37 instance's Node answers this process's version (`version-sensitive.txt`). */
const newRepo = () => stackRepo(scratch, process.version);

function must(d: Daemon | null): Daemon {
  expect(d).not.toBeNull();
  return d as Daemon;
}

/** Holds the registry's lock as a live writer of this process would; the returned call lets it go. */
function holdRegistry(repo: StackRepo): () => void {
  const lock = `${machinesPath(repo.env)}.lock`;
  writeFileSync(lock, `${process.pid} held-by-test\n`);
  return () => unlinkSync(lock);
}

const creates = (repo: StackRepo) =>
  repo.api.calls.filter((c) => c.method === "POST" && c.path === "/v1/instances").length;

describe("a cap added to a pool the daemon loaded without one (B1)", { timeout: 30_000 }, () => {
  it.each([
    ["local", { provider: "local" }],
    ["ssh", lan("lan-box")],
  ])("a %s pool full now is passed by the walk", async (_kind, pool) => {
    const repo = await newRepo();
    // A stack of one `ssh` pool starts eager by default: on-demand, it walks only at the wake.
    const entry = { stack: ["p"], start: "on-demand", whenFull: "not-run" };
    repo.settings({ p: pool }, entry);
    const a = must(daemonAt(repo, repo.main));
    const runner = a.wrap();
    repo.settings({ p: { ...pool, maxLeases: 1 } }, entry);
    const b = must(daemonAt(repo, repo.worktree("w2")));
    b.wrap();
    b.remote.dormancy.wake();
    await until(() => b.pools.at(-1) === "p");
    a.remote.dormancy.wake();
    const report = await runner.run([fileOf("vitest")], background());
    expect(a.ran).toEqual([]);
    expect(report.failure).toMatch(/no pool free \(p full 1\/1\)/);
    expect(repo.slots()).toHaveLength(1);
  });

  it("a later reach of the bound Agent37 pool, full now, makes no second machine", async () => {
    const repo = await newRepo();
    const uncapped = repo.agent37();
    repo.settings({ cloud: uncapped }, { stack: ["cloud"], whenFull: "not-run" });
    const a = must(daemonAt(repo, repo.main));
    const runner = a.wrap();
    a.remote.dormancy.wake();
    await until(() => a.summaries.at(-1)?.includes(": awake;") === true);
    await runner.run([fileOf("vitest")], background());
    expect(repo.slots(), "no cap, no slot").toEqual([]);
    expect((await a.remote.sleepRemote()).kind).toBe("slept");

    repo.settings(
      { cloud: { ...uncapped, maxLeases: 1 } },
      { stack: ["cloud"], whenFull: "not-run" },
    );
    const b = must(daemonAt(repo, repo.worktree("w2")));
    b.wrap();
    b.remote.dormancy.wake();
    await until(() => b.pools.at(-1) === "cloud");
    const report = await runner.run([fileOf("vitest")], background());
    expect(report.failure).toMatch(/pool cloud full 1\/1/);
    expect(a.ran).toEqual(["remote vitest"]);
    expect(creates(repo), "one machine, the one the other worktree claimed").toBe(1);
    expect(repo.slots()).toHaveLength(1);
    expect(repo.machines().filter((m) => m.lease != null)).toHaveLength(1);
  });
});

describe("the slot at the exit (B2)", { timeout: 30_000 }, () => {
  it("a heartbeat waiting for the registry lock at the exit leaves no slot record", async () => {
    const repo = await newRepo();
    repo.settings({ local: { provider: "local", maxLeases: 1 } }, { stack: ["local"] });
    const d = must(daemonAt(repo, repo.main, { heartbeatMs: 30 }));
    d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.pools.at(-1) === "local");
    // Another writer took the slot away (a prune), then holds the lock: the next beats wait on it.
    await changeMachinesSoon(repo.env, (machines) => machines.filter((m) => m.provider !== "slot"));
    const letGo = holdRegistry(repo);
    await sleep(100);
    d.remote.beginExit();
    const released = d.remote.release();
    await sleep(100);
    letGo();
    await released;
    await sleep(300);
    expect(repo.slots()).toEqual([]);
  });

  it("a slot claim waiting for the lock at the exit (a reach and its fallback) leaves no slot record", async () => {
    const repo = await newRepo();
    repo.settings(
      { cloud: repo.agent37({ maxLeases: 2, whenLost: "local" }) },
      { stack: ["cloud"] },
    );
    const d = must(daemonAt(repo, repo.main, { heartbeatMs: 30 }));
    const runner = d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.summaries.at(-1)?.includes(": awake;") === true);
    expect((await d.remote.sleepRemote()).kind).toBe("slept");
    expect(repo.slots()).toEqual([]);
    const letGo = holdRegistry(repo);
    const ran = runner.run([fileOf("vitest")], background());
    await sleep(100);
    d.remote.beginExit();
    const released = d.remote.release();
    await sleep(100);
    letGo();
    await released;
    await ran.catch(() => {});
    await sleep(300);
    expect(repo.slots()).toEqual([]);
    expect(repo.machines().filter((m) => m.lease != null)).toEqual([]);
  });

  it("a lease renewal carrying the slot, waiting for the lock at the exit, leaves neither", async () => {
    const repo = await newRepo();
    repo.settings({ cloud: repo.agent37({ maxLeases: 2 }) }, { stack: ["cloud"] });
    const d = must(daemonAt(repo, repo.main, { heartbeatMs: 30 }));
    d.wrap();
    d.remote.dormancy.wake();
    await until(() => d.summaries.at(-1)?.includes(": awake;") === true);
    expect(repo.slots()).toHaveLength(1);
    const letGo = holdRegistry(repo);
    await sleep(100);
    d.remote.beginExit();
    const released = d.remote.release();
    await sleep(100);
    letGo();
    await released;
    await sleep(300);
    expect(repo.slots()).toEqual([]);
    expect(repo.machines().filter((m) => m.lease != null)).toEqual([]);
  });
});
