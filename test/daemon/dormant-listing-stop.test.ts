import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { slowSlotDir, takePermit } from "../../src/core/slow/slot.js";
import { DORMANT_LISTING_LOCK_FILE } from "../../src/core/slow/slot-files.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import { hostsOf } from "../runner-host/process-helpers.js";
import { dormantWorld } from "./dormant-daemon-fixture.js";
import { SLOW, waitFor } from "./helpers.js";

/*
 * Spec 026 D27.4 (row 026-68): a daemon stopped while its dormant listing
 * waits for the host-wide permit, or while the listing's host answers,
 * stops at once and leaves no runner host and no permit held.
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
});
