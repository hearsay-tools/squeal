import { describe, expect, it } from "vitest";
import { daemonSuite, diagnose, type FixtureRepo, runnerHosts } from "../daemon/helpers.js";
import { buildPluginDist } from "./spec-026-build.js";
import { STOP_MIRROR } from "./spec-026-part5-fixture.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import { eventually, slice1World, stopHooks } from "./spec-026-slice1-fixture.js";

/*
 * Spec 026 Part 5 (row 026-68) end to end, through the plugin's bundled CLI
 * built from this worktree, an `agent37` lane over the mock Agent37 API and
 * a fake `ssh` whose every instance is a directory of this machine
 * (`spec-026-slice1-fixture.ts`). Under the `"remote-key"` default, one
 * worktree's connect records the machine it verified (D26); a fresh
 * worktree then lists on this machine, keys under that machine and adopts
 * the first one's results with no API call (D27, D28). Stop on a listed
 * dormant worktree with files still unknown wakes nothing (D14.5) and,
 * with nothing required, says nothing.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);

interface Status {
  readonly testFilesListed?: boolean;
  readonly remoteState?: string;
  readonly remote?: string;
  readonly testFileCounts?: { readonly current: number; readonly unknown: number };
}

async function status(repo: FixtureRepo): Promise<Status> {
  return JSON.parse((await cli(repo, "status", "--json")).stdout) as Status;
}

/** Polls `status --json` of `repo` every 500 ms until `check` holds, at most `ms`. */
async function statusUntil(
  repo: FixtureRepo,
  check: (s: Status) => boolean,
  ms = 120_000,
): Promise<Status> {
  const deadline = Date.now() + ms;
  let last = await status(repo);
  while (!check(last) && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 500));
    last = await status(repo);
  }
  return last;
}

describe("spec 026 Part 5 end to end (row 026-68)", { timeout: 600_000 }, () => {
  it("1. remote-key: after one worktree connected, a fresh one lists, keys under that machine and adopts with 0 API calls", async () => {
    const world = await slice1World(suite);
    const first = world.repo;
    const a = await served(first);
    // A fresh worktree of a clone that never connected under remote-key lists nothing.
    const unlisted = await statusUntil(first, (s) => s.remoteState === "dormant", 30_000);
    expect(unlisted.testFilesListed, diagnose(first, a)).toBe(false);
    expect(world.api.calls).toEqual([]);

    const ran = await cli(first, "run", "--all", "--wait", "300000");
    expect(ran.code, ran.out).toBe(0);
    const done = await status(first);
    expect(done.testFileCounts?.current, diagnose(first, a)).toBeGreaterThanOrEqual(4);
    expect(world.api.calls.length, "the run woke the remote").toBeGreaterThan(0);

    const calls = world.api.calls.length;
    const second = world.worktree("second");
    const b = await served(second);
    const adopted = await statusUntil(
      second,
      (s) => (s.testFileCounts?.current ?? 0) >= (done.testFileCounts?.current ?? 0),
    );
    expect(adopted.testFileCounts?.current, diagnose(second, b)).toBe(done.testFileCounts?.current);
    expect(adopted).toMatchObject({ testFilesListed: true, remoteState: "dormant" });
    // D29.3: the line names the machine its keys are for.
    expect(adopted.remote).toMatch(/^agent37 \(\w+\/\w+, Node v[\d.]+, dormant\): starts on/);
    const text = (await cli(second, "status")).out;
    expect(text).toMatch(/^Remote: agent37 \(\w+\/\w+, Node v[\d.]+, dormant\): starts on/m);
    expect(world.api.calls.length, "no API call for the second worktree").toBe(calls);
    expect(
      await eventually(() => runnerHosts(second.root).length === 0, 10_000),
      "no local host left",
    ).toBe(true);
  });

  it("7. Stop on the mirrored config, listed and dormant with files unknown, wakes nothing and is silent", async () => {
    const world = await slice1World(suite, { environmentMode: "match-local" }, STOP_MIRROR);
    const { repo } = world;
    const spawned = await served(repo);
    const listed = await statusUntil(repo, (s) => s.testFilesListed === true, 60_000);
    expect(listed, diagnose(repo, spawned)).toMatchObject({ remoteState: "dormant" });
    expect(listed.testFileCounts?.unknown ?? 0).toBeGreaterThan(0);

    const stops = await stopHooks(suite, repo);
    // Row 026-68's report: with nothing required (no full, slow or required group, no blocking
    // on failures), Stop lets the agent stop and says nothing, unknown files included.
    expect(stops, JSON.stringify(stops)).toEqual([
      { code: 0, stdout: expect.stringMatching(/^\s*$/) },
      { code: 0, stdout: expect.stringMatching(/^\s*$/) },
    ]);
    await new Promise((resolve) => setTimeout(resolve, 2_000));
    expect(world.api.calls, "Stop wakes nothing").toEqual([]);
    expect(world.ssh()).toEqual([]);
    expect((await status(repo)).remoteState).toBe("dormant");
  });
});
