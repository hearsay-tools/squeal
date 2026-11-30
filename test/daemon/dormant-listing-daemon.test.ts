import { describe, expect, it } from "vitest";
import { readStatus } from "../../src/core/status/snapshot.js";
import { hostsOf } from "../runner-host/process-helpers.js";
import {
  ADOPTED,
  currentPasses,
  dormantWorld,
  GENERATED,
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
});
