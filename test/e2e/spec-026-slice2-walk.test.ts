import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { daemonSuite, diagnose, type FixtureRepo, stopProcess } from "../daemon/helpers.js";
import { git } from "../hash/git-repo.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import { poolOf, slice2World } from "./spec-026-slice2-fixture.js";

/*
 * Spec 026 row 026-56, Slice 2 cases 1 to 3 (D19.3, D20.3, D20.4): real
 * daemons from the plugin's bundled CLI walk a stack. Two worktrees racing
 * for a pool's last lease: one binds it, the other the next pool, and no
 * second VM is made over the cap. A cloud pool whose API answers 503, or
 * whose connect times out, is passed: the next pool binds and no slot
 * record is left. A failing `remote.setup` binds the first pool and never
 * spills to the next.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const CREATE = /^\/v1\/instances$/;

const edit = (repo: FixtureRepo, path: string, line: string) =>
  appendFileSync(join(repo.root, path), `\n${line}\n`);

async function waited(repo: FixtureRepo, path: string, why: () => string): Promise<void> {
  const ran = await cli(repo, "status", "--wait", "180000", path);
  expect(ran.out, why()).toMatch(/each with a current result/);
}

describe("spec 026 Slice 2 walk end to end (row 026-56)", { timeout: 600_000 }, () => {
  it("1. two worktrees race for a cloud pool's last lease: one binds it, the other the next pool", async () => {
    const world = await slice2World(suite);
    const a = world.repo;
    const b = world.worktree("wt-b");
    world.stack({ cloud: world.cloud({ maxLeases: 1 }), "lan-1": world.lan("lan-1") }, [
      "cloud",
      "lan-1",
    ]);
    const daemonA = await served(a);
    const daemonB = await served(b);
    const why = () => `${diagnose(a, daemonA)}\n${diagnose(b, daemonB)}`;
    expect(world.api.calls, "dormant until an edit").toEqual([]);
    edit(a, "src/math.ts", "export const twice = (n: number) => n * 2;");
    edit(b, "src/math.ts", "export const thrice = (n: number) => n * 3;");
    await Promise.all([waited(a, "src/math.ts", why), waited(b, "src/math.ts", why)]);

    const poolA = (await poolOf(suite, a)).remotePool;
    const poolB = (await poolOf(suite, b)).remotePool;
    expect([poolA, poolB].sort(), why()).toEqual(["cloud", "lan-1"]);
    const [holder, other] = poolA === "cloud" ? [a, b] : [b, a];
    expect(world.count("POST", CREATE), "one VM under maxLeases 1").toBe(1);
    const slots = world.slots();
    expect(
      slots.map((s) => [s.pool, s.slotIndex, s.worktreeId]),
      JSON.stringify(slots),
    ).toEqual([["cloud", 0, holder.worktreeId]]);
    expect((await cli(other, "status")).out, why()).toMatch(
      /^Remote: pool lan-1: .*cloud full 1\/1/m,
    );
    expect(world.sshTo("lan-1"), "the next pool was reached").toBeGreaterThan(0);
    await stopProcess(daemonB);
  });

  it("2a. the cloud pool's API answers 503: the next pool binds and no slot record is left", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    world.stack(
      { cloud: world.cloud({ maxLeases: 2 }, world.busy.url), "lan-1": world.lan("lan-1") },
      ["cloud", "lan-1"],
    );
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    expect(world.busy.calls, why()).toContain("POST /v1/instances");
    expect((await poolOf(suite, repo)).remotePool, why()).toBe("lan-1");
    expect(world.slots(), "the cloud pool's slot is gone").toEqual([]);
    expect(world.machinesOnly().filter((m) => m.provider === "agent37")).toEqual([]);
    expect((await cli(repo, "status")).out, why()).toMatch(
      /^Remote: pool lan-1: .*cloud unreachable/m,
    );
  });

  it("2b. the cloud pool's connect times out: the next pool binds and no slot record is left", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    world.unreachable("*.agent37.app");
    world.stack({ cloud: world.cloud({ maxLeases: 2 }), "lan-1": world.lan("lan-1") }, [
      "cloud",
      "lan-1",
    ]);
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    expect(world.count("POST", CREATE), why()).toBe(1);
    expect((await poolOf(suite, repo)).remotePool, why()).toBe("lan-1");
    expect(world.slots(), "the cloud pool's slot is gone").toEqual([]);
    const cloud = world.machinesOnly().filter((m) => m.pool === "cloud");
    expect(
      cloud.filter((m) => m.lease?.worktreeId === repo.worktreeId),
      "no lease on the cloud machine",
    ).toEqual([]);
    expect((await cli(repo, "status")).out, why()).toMatch(
      /^Remote: pool lan-1: .*cloud unreachable/m,
    );
  });

  it("3. a failing remote.setup on the first pool binds it and does not spill", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    withSetup(
      repo,
      '#!/bin/sh\ncase "$HOME" in */lan-1) echo "no toolchain on lan-1" >&2; exit 3 ;; esac\n',
    );
    world.stack({ "lan-1": world.lan("lan-1", { maxLeases: 1 }), "lan-2": world.lan("lan-2") }, [
      "lan-1",
      "lan-2",
    ]);
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await cli(repo, "status", "--wait", "120000", "src/math.ts");
    expect((await poolOf(suite, repo)).remotePool, why()).toBe("lan-1");
    const status = (await cli(repo, "status")).out;
    expect(status, why()).toMatch(/^Remote: pool lan-1: .*refused \(remote\.setup /m);
    expect(status).toContain("no toolchain on lan-1");
    expect(world.sshTo("lan-2"), "never spilled to lan-2").toBe(0);
    expect(
      world.slots().map((s) => [s.pool, s.worktreeId]),
      "bound with its slot",
    ).toEqual([["lan-1", repo.worktreeId]]);
  });
});

/** Commits `script` as `.squeal/setup.sh` and names it `remote.setup` in `squeal.config.json`. */
function withSetup(repo: FixtureRepo, script: string): void {
  const config = join(repo.root, "squeal.config.json");
  const value = JSON.parse(readFileSync(config, "utf8")) as Record<string, unknown>;
  writeFileSync(config, `${JSON.stringify({ ...value, remote: { setup: ".squeal/setup.sh" } })}\n`);
  mkdirSync(join(repo.root, ".squeal"), { recursive: true });
  writeFileSync(join(repo.root, ".squeal/setup.sh"), script, { mode: 0o755 });
  git(repo.root, ["add", "-A"]);
  git(repo.root, ["commit", "-qm", "remote setup"]);
}
