import { describe, expect, it, onTestFinished } from "vitest";
import { assembleRunners } from "../../../src/core/daemon/runner-assembly/assemble.js";
import {
  readContainerSummary,
  writeContainerSummary,
} from "../../../src/core/status/container-status.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { createFakeHost, createFakeRemote, createFakeVitest, UNIT_NODE_TEST } from "./host.js";

/*
 * Row 011-482 repair (wave 143): no added microtask yield after the remote's
 * creation (before the container route clears the summary) or after the listed
 * sets are built (before the composite is wrapped with `trackRuns`).
 */

describe("runner assembly adds no microtask yields (row 011-482)", () => {
  it("clears a stale container summary before a microtask queued at remote creation runs", async () => {
    const { repo, store, host } = createFakeHost();
    writeContainerSummary(store, repo.worktreeId, "container stale (ready)");

    const fakeVitest = createFakeVitest();
    let summaryAtMicrotask: Promise<string | undefined> | null = null;
    const fakeRemote = createFakeRemote({
      onCreate: () => {
        summaryAtMicrotask = new Promise<string | undefined>((resolve) => {
          queueMicrotask(() => resolve(readContainerSummary(store, repo.worktreeId)));
        });
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(summaryAtMicrotask).not.toBeNull();
    expect(await summaryAtMicrotask).toBeUndefined();
  });

  it("calls host.trackRuns before a microtask queued on the first remote.wrap runs", async () => {
    let trackRunsCalls = 0;
    const { host } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
      overrides: {
        trackRuns: (runner) => {
          trackRunsCalls += 1;
          return runner;
        },
      },
    });

    const fakeVitest = createFakeVitest();
    let trackRunsAtMicrotask: Promise<number> | null = null;
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        if (trackRunsAtMicrotask === null) {
          trackRunsAtMicrotask = new Promise<number>((resolve) => {
            queueMicrotask(() => resolve(trackRunsCalls));
          });
        }
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(trackRunsAtMicrotask).not.toBeNull();
    expect(await trackRunsAtMicrotask).toBe(1);
  });
});
