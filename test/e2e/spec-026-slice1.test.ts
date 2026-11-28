import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { daemonSuite, diagnose, type FixtureRepo, runnerHosts } from "../daemon/helpers.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, sampleLocalHosts, served as servedIn } from "./spec-026-remote-fixture.js";
import { slice1World, stopHooks } from "./spec-026-slice1-fixture.js";

/*
 * Spec 026 row 026-48: Slice 1 (Part 3, D14 to D17) end to end, through the
 * plugin's bundled CLI built from this worktree as the daemon, an `agent37`
 * lane over the mock Agent37 API, and a fake `ssh` whose every instance is
 * a directory of this machine (`spec-026-slice1-fixture.ts`).
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const CREATE = /^\/v1\/instances$/;

const settle = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

describe("spec 026 Slice 1 end to end (row 026-48)", { timeout: 600_000 }, () => {
  it("1. a fresh worktree's agent37 lane stays dormant: no API call, no host, an honest status", async () => {
    const world = await slice1World(suite);
    const { repo } = world;
    const sampler = sampleLocalHosts(repo.root);
    const spawned = await served(repo);
    await settle(3_000);
    const status = await cli(repo, "status");
    expect(status.out, diagnose(repo, spawned)).toContain(
      "tests not listed: remote dormant (starts on first code edit or squeal run)",
    );
    const json = JSON.parse((await cli(repo, "status", "--json")).stdout) as {
      remoteState?: string;
    };
    expect(json.remoteState).toBe("dormant");
    expect(world.api.calls, "no Agent37 API call").toEqual([]);
    expect(world.ssh(), "no ssh to any machine").toEqual([]);
    expect(sampler.stop(), "local runner hosts").toBe(0);
    expect(runnerHosts(repo.root)).toEqual([]);
  });

  it("2. a docs edit, status, Stop and code --base leave it dormant; a code edit wakes one machine", async () => {
    const world = await slice1World(suite);
    const { repo } = world;
    const sampler = sampleLocalHosts(repo.root);
    const spawned = await served(repo);
    const why = () => diagnose(repo, spawned);
    mkdirSync(join(repo.root, "docs"), { recursive: true });
    writeFileSync(join(repo.root, "docs/foo.md"), "# Foo\n\nNo code here.\n");
    const read = await cli(repo, "status", "docs/foo.md");
    expect(read.out, why()).toMatch(/^Revision: [1-9]/m);
    await cli(repo, "status");
    const stops = await stopHooks(suite, repo);
    expect(
      stops.map((s) => s.code),
      JSON.stringify(stops),
    ).toEqual([0, 0]);
    await cli(repo, "code", "--base", "main");
    await settle(2_000);
    expect(world.api.calls, `no Agent37 API call\n${why()}`).toEqual([]);
    expect(world.ssh()).toEqual([]);
    expect((await cli(repo, "status")).out).toContain("remote dormant");

    appendFileSync(
      join(repo.root, "src/math.ts"),
      "\nexport const twice = (a: number) => a * 2;\n",
    );
    const woke = await cli(repo, "status", "--wait", "180000", "src/math.ts");
    expect(woke.out, why()).toMatch(/1 test file, each with a current result/);
    expect(world.count("POST", CREATE), "one machine created").toBe(1);
    expect((await cli(repo, "status")).out).not.toContain("remote dormant");
    expect(sampler.stop(), "local runner hosts").toBe(0);
  });

  it("2a. a wait on a docs path of a dormant worktree says it is dormant, not still starting (D14.6)", async () => {
    const world = await slice1World(suite);
    const { repo } = world;
    const spawned = await served(repo);
    mkdirSync(join(repo.root, "docs"), { recursive: true });
    writeFileSync(join(repo.root, "docs/foo.md"), "# Foo\n");
    const docs = await cli(repo, "status", "--wait", "20000", "docs/foo.md");
    expect(world.api.calls, "a docs path does not wake").toEqual([]);
    expect(docs.out, diagnose(repo, spawned)).not.toContain("still starting");
    expect(docs.out).toContain("remote dormant");
  });
});
