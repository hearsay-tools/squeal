import { describe, expect, it } from "vitest";
import { machineText } from "../../src/core/runner-host/remote/remote-key.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { hostsOf } from "../runner-host/process-helpers.js";
import {
  ADOPTED,
  currentPasses,
  dormantWorld,
  FILES,
  GENERATED,
  type Started,
  THIS_MACHINE,
  testStates,
} from "./dormant-daemon-fixture.js";
import { SLOW, waitFor } from "./helpers.js";

/*
 * Spec 026 D27, D28 (row 026-68): in a real daemon, a clean worktree whose
 * remote is dormant lists its tests on this machine and adopts the results
 * another worktree of the clone stored, with no provider call and no wake,
 * and leaves no local runner host behind.
 */

/** `squeal status --json`'s unknown files of `root`, by path. */
function unknownFiles(root: string): string[] {
  const status = readStatus(root);
  if (!("unknownTestFiles" in status)) return [];
  return (status.unknownTestFiles?.files ?? []).map((f) => f.testFile.path);
}

describe("a dormant worktree's daemon lists on this machine (row 026-68)", SLOW, () => {
  it("adopts another worktree's stored results with 0 API calls and no host left", async () => {
    const world = await dormantWorld();
    world.lane({ environmentMode: "match-local" });
    const second = world.worktree("second");
    const before = hostsOf("vitest");
    const d = await world.start(second);
    await d.daemon.ready;
    await waitFor(() => currentPasses(second) === ADOPTED, 60_000, "the adopted results").catch(
      (error: Error) => {
        throw new Error(`${error.message}\n${d.logs.join("\n")}`);
      },
    );
    expect(
      testStates(second).every((k) => k.origin?.kind === "inherited"),
      "every result inherited",
    ).toBe(true);
    expect(unknownFiles(second.root)).toEqual([GENERATED]);
    expect(readStatus(second.root)).toMatchObject({
      testFilesListed: true,
      remoteState: "dormant",
    });
    expect(world.api.calls, "no Agent37 API call").toEqual([]);
    expect(world.ssh(), "no ssh").toEqual([]);
    expect(d.logs.filter((line) => line.includes("woken"))).toEqual([]);
    await waitFor(
      () => hostsOf("vitest").length === before.length,
      10_000,
      "the listing's host closed",
    );
  });

  it("under remote-key with no record lists nothing and starts no host", async () => {
    const world = await dormantWorld();
    world.lane({});
    const second = world.worktree("second");
    const before = hostsOf("vitest");
    const d = await world.start(second);
    await d.daemon.ready;
    await settled(d);
    expect(d.logs).toContain(
      'dormant listing: none, no remote machine verified under "remote-key" for this stack yet',
    );
    expect(readStatus(second.root)).toMatchObject({
      testFilesListed: false,
      remoteState: "dormant",
    });
    expect(hostsOf("vitest")).toEqual(before);
    expect(world.api.calls).toEqual([]);
  });

  it("under remote-key keys under the recorded machine, which status names", async () => {
    const world = await dormantWorld();
    world.lane({});
    world.record(THIS_MACHINE);
    const second = world.worktree("second");
    const d = await world.start(second);
    await d.daemon.ready;
    await waitFor(() => currentPasses(second) === ADOPTED, 60_000, "the adopted results");
    const status = readStatus(second.root);
    expect(status).toMatchObject({ testFilesListed: true, remoteState: "dormant" });
    expect("remote" in status ? status.remote : "").toBe(
      `agent37 (${machineText(THIS_MACHINE)}, dormant): starts on first code edit or squeal run`,
    );
    expect(world.api.calls).toEqual([]);

    // Another machine recorded: the files are listed under its keys, where nothing is stored.
    const arm = { nodeVersion: "v26.0.0-test", platform: "linux", arch: "arm64" };
    world.record(arm);
    const third = world.worktree("third");
    const t = await world.start(third);
    await t.daemon.ready;
    await settled(t);
    expect(readStatus(third.root)).toMatchObject({ testFilesListed: true, remoteState: "dormant" });
    expect(unknownFiles(third.root)).toHaveLength(FILES);
    expect(currentPasses(third)).toBe(0);
    expect(world.api.calls).toEqual([]);
  });

  it("listWhenDormant false lists nothing and starts no host", async () => {
    const world = await dormantWorld();
    world.lane({ environmentMode: "match-local", listWhenDormant: false });
    const second = world.worktree("second");
    const before = hostsOf("vitest");
    const d = await world.start(second);
    await d.daemon.ready;
    await new Promise((resolve) => setTimeout(resolve, 3_000));
    expect(d.logs.filter((line) => line.startsWith("dormant listing"))).toEqual([]);
    expect(readStatus(second.root)).toMatchObject({
      testFilesListed: false,
      remoteState: "dormant",
    });
    expect(hostsOf("vitest")).toEqual(before);
    expect(world.api.calls).toEqual([]);
  });
});

/** Waits for the daemon's log line that ends a listing: listed or none. */
async function settled(d: Started): Promise<void> {
  await waitFor(
    () => d.logs.some((line) => /^dormant listing: (none|\d+ test files)/.test(line)),
    60_000,
    "the listing settled",
  );
  // The apply turn follows the call's answer.
  await new Promise((resolve) => setTimeout(resolve, 1_000));
}
