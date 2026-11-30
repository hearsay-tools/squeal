import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { slowSlotDir, takePermit } from "../../src/core/slow/slot.js";
import { DORMANT_LISTING_LOCK_FILE } from "../../src/core/slow/slot-files.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import { git } from "../hash/git-repo.js";
import { hostsOf } from "../runner-host/process-helpers.js";
import { type DormantWorld, dormantWorld } from "./dormant-daemon-fixture.js";
import type { FixtureRepo } from "./helpers.js";
import { SLOW, waitFor } from "./helpers.js";

/*
 * Spec 026 D27.4 (row 026-68): a daemon stopped while its dormant listing
 * waits for the host-wide permit, or while the listing's host answers,
 * stops at once and leaves no runner host and no permit held. Review
 * 0.1.680: the same while the host is still starting, its config load hung,
 * at a stop and at a wake, so the host's adapter never exists.
 */

const OWNER = { pid: process.pid, worktreeId: "wt-other" as WorktreeId };

/** The permit's lock file of the daemons of `env`. */
function permitPath(env: NodeJS.ProcessEnv): AbsolutePath {
  return join(slowSlotDir(env), DORMANT_LISTING_LOCK_FILE) as AbsolutePath;
}

/** Whether the permit is free now: taken and released at once. */
function permitFree(env: NodeJS.ProcessEnv): boolean {
  const permit = takePermit(permitPath(env), OWNER);
  permit?.close();
  return permit !== null;
}

describe("a daemon stopped during its dormant listing (row 026-68)", SLOW, () => {
  it("while it waits for the permit: the stop is prompt, no host started", async () => {
    const world = await dormantWorld();
    world.lane({ environmentMode: "match-local" });
    const second = world.worktree("second");
    // Another worktree's listing holds the permit.
    const held = takePermit(permitPath(second.env), OWNER);
    expect(held).not.toBeNull();
    let open = true;
    const release = () => {
      if (open) held?.close();
      open = false;
    };
    onTestFinished(release);
    const before = hostsOf("vitest");
    const d = await world.start(second);
    await d.daemon.ready;
    await new Promise((resolve) => setTimeout(resolve, 1_000));
    const began = performance.now();
    await d.stop();
    expect(performance.now() - began, "the exit waits for no permit").toBeLessThan(10_000);
    expect(d.logs).toContainEqual(expect.stringMatching(/^dormant listing: none, aborted/));
    expect(hostsOf("vitest")).toEqual(before);
    release();
    expect(permitFree(second.env)).toBe(true);
  });

  it("while its host answers: the host is closed and the permit released", async () => {
    const world = await dormantWorld();
    world.lane({ environmentMode: "match-local" });
    const second = world.worktree("second");
    const before = hostsOf("vitest");
    const d = await world.start(second);
    await waitFor(() => hostsOf("vitest").length > before.length, 30_000, "the listing's host");
    await d.stop();
    expect(d.logs.filter((line) => /^dormant listing: \d+ test files/.test(line))).toEqual([]);
    expect(hostsOf("vitest"), "no host left").toEqual(before);
    expect(permitFree(second.env), "no permit held").toBe(true);
    expect(world.api.calls).toEqual([]);
  });

  it("while its host is still starting: the stop is prompt and ends the host", async () => {
    const world = await dormantWorld();
    const second = hungWorktree(world);
    const d = await world.start(second);
    await hungHost(second);
    const began = performance.now();
    await d.stop();
    expect(performance.now() - began, "well under the 10 s deadline").toBeLessThan(5_000);
    expect(d.logs).toContainEqual(expect.stringMatching(/^dormant listing: none, aborted/));
    expect(await hostsGone(second), "no host left").toEqual([]);
    expect(permitFree(second.env), "the permit is free for a second listing").toBe(true);
    expect(world.api.calls).toEqual([]);
  });

  it("while its host is still starting: a wake ends the listing and the host", async () => {
    const world = await dormantWorld();
    const second = hungWorktree(world);
    const d = await world.start(second);
    await hungHost(second);
    const began = performance.now();
    // A code edit wakes the remote (D14.4, D14.5); the wake aborts the listing (D27.4).
    appendFileSync(join(second.root, "src/math.ts"), "export const woken = 1;\n");
    await waitFor(
      () => d.logs.some((line) => /^dormant listing: none, aborted/.test(line)),
      5_000,
      "the listing's abort",
    );
    expect(performance.now() - began, "well under the 10 s deadline").toBeLessThan(5_000);
    expect(await hostsGone(second), "no listing host left").toEqual([]);
    expect(permitFree(second.env), "the permit is free for a second listing").toBe(true);
  });
});

/** A config whose load never ends: the listing host's `start` never answers. */
const HUNG_CONFIG = "await new Promise(() => setInterval(() => {}, 1_000));\nexport default {};\n";

/** A clean worktree of the clone whose committed Vitest config never loads. */
function hungWorktree(world: DormantWorld): FixtureRepo {
  world.lane({ environmentMode: "match-local" });
  const second = world.worktree("second");
  const config = join(second.root, "vitest.config.ts");
  expect(readFileSync(config, "utf8")).not.toBe(HUNG_CONFIG);
  writeFileSync(config, HUNG_CONFIG);
  git(second.root, ["commit", "-qam", "a config that never loads"]);
  return second;
}

/** The Vitest runner hosts this process started over `repo`'s root. */
function hostsAt(repo: FixtureRepo): number[] {
  return hostsOf("vitest").filter((pid) => {
    try {
      return readFileSync(`/proc/${pid}/cmdline`, "latin1").split("\0").includes(repo.root);
    } catch {
      return false;
    }
  });
}

/** Until the listing's host over `repo` runs, then a second more: its config load hangs. */
async function hungHost(repo: FixtureRepo): Promise<void> {
  await waitFor(() => hostsAt(repo).length > 0, 30_000, "the listing's host");
  await new Promise((resolve) => setTimeout(resolve, 1_000));
  expect(hostsAt(repo), "the host is still starting").not.toEqual([]);
}

/** The hosts over `repo` once their exits are reaped, at most 3 s after. */
async function hostsGone(repo: FixtureRepo): Promise<number[]> {
  const until = Date.now() + 3_000;
  while (Date.now() < until && hostsAt(repo).length > 0) {
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return hostsAt(repo);
}
