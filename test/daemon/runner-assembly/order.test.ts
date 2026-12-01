import { describe, expect, it, onTestFinished } from "vitest";
import { assembleRunners } from "../../../src/core/daemon/runner-assembly/assemble.js";
import {
  readContainerSummary,
  writeContainerSummary,
} from "../../../src/core/status/container-status.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { delay } from "../helpers.js";
import { createFakeHost, createFakeRemote, createFakeVitest, UNIT_NODE_TEST } from "./host.js";

/*
 * Row 011-482 (design `runner-assembly.md`, "The rules as code"):
 * holds the six assembly order rules plus the handle's pre-remote and
 * failed-build invariants directly against `assembleRunners(host, parts)`.
 */

describe("runner assembly order rules (row 011-482)", () => {
  it("rule 1: gate exists before remote creation (onBound during create and after) and attaches immediately", async () => {
    const { host } = createFakeHost();
    const fakeVitest = createFakeVitest();
    let attachedBeforeListingAwait: Promise<boolean> | null = null;
    const fakeRemote = createFakeRemote({
      dormant: true,
      onCreate: (options) => {
        // Gate already exists: calling onBound synchronously inside remote creation does not throw.
        options.onBound?.();
        // attachRemote runs synchronously after creation, before dormantListing awaits.
        attachedBeforeListingAwait = new Promise<boolean>((resolve) => {
          queueMicrotask(() => resolve(fakeRemote.getCounts().dormancyReads > 0));
        });
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(attachedBeforeListingAwait).not.toBeNull();
    expect(await attachedBeforeListingAwait).toBe(true);

    let boundCalls = 0;
    opened.loop.runnerGate.onRemoteBound(() => {
      boundCalls += 1;
    });
    fakeRemote.getLastOptions()?.onBound?.();
    expect(boundCalls).toBe(1);

    expect(opened.loop.runnerGate.remoteDormant()).toBe(true);
    fakeRemote.setDormant(false);
    expect(opened.loop.runnerGate.remoteDormant()).toBe(false);
  });

  it("rule 2: exiting() true calls beginExit right after creation, before remote.wrap", async () => {
    const { host } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
      exiting: () => true,
    });
    const fakeVitest = createFakeVitest();
    const fakeRemote = createFakeRemote();

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(fakeRemote.getCounts().beginExit).toBe(1);
    const beginExitAt = fakeRemote.events.indexOf("beginExit");
    const firstWrapAt = fakeRemote.events.findIndex((event) => event.startsWith("wrap:"));
    expect(beginExitAt).toBeGreaterThanOrEqual(0);
    expect(firstWrapAt).toBeGreaterThan(beginExitAt);
  });

  it("rule 2: exiting() false with a held Vitest open routes assembly.beginExit() to the remote while opened is pending", async () => {
    const { host } = createFakeHost({ exiting: () => false });
    const fakeVitest = createFakeVitest({ hold: true });
    onTestFinished(() => fakeVitest.release());
    const fakeRemote = createFakeRemote();

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    let settled = false;
    const tracked = assembly.opened.then(
      () => {
        settled = true;
      },
      () => {
        settled = true;
      },
    );
    void tracked;

    await Promise.race([fakeVitest.started, assembly.opened]);
    expect(settled).toBe(false);
    expect(fakeRemote.getCounts().beginExit).toBe(0);

    assembly.beginExit();
    expect(fakeRemote.getCounts().beginExit).toBe(1);
    expect(settled).toBe(false);

    fakeVitest.release();
    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());
  });

  it("rule 3: remote wraps node:test and Vitest, release runs once on closeRunner, and no remote leaves dormantListing absent", async () => {
    const withRemote = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    const fakeVitest = createFakeVitest();
    const fakeRemote = createFakeRemote();

    const assembly = assembleRunners(withRemote.host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    await assembly.opened;

    const wrappedRunners = fakeRemote.wrapped.map((spec) => spec.runner);
    expect(wrappedRunners).toContain("node-test");
    expect(wrappedRunners).toContain("vitest");

    await assembly.closeRunner();
    expect(fakeRemote.getCounts().release).toBe(1);

    const withoutRemote = createFakeHost();
    const fakeVitest2 = createFakeVitest();
    const noRemoteAssembly = assembleRunners(withoutRemote.host, {
      vitest: fakeVitest2.create,
      remote: () => null,
    });
    const openedWithoutRemote = await noRemoteAssembly.opened;
    onTestFinished(() => noRemoteAssembly.closeRunner());

    expect("dormantListing" in openedWithoutRemote.loop).toBe(false);
    expect(noRemoteAssembly.sleepRemote()).toBeUndefined();
  });

  it("rule 4: container route clears a stale container summary before listed sets call remote.wrap", async () => {
    const { repo, store, host } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    writeContainerSummary(store, repo.worktreeId, "container stale (ready)");

    const fakeVitest = createFakeVitest();
    const summaryAtFirstWrap: (string | undefined)[] = [];
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        if (summaryAtFirstWrap.length === 0) {
          summaryAtFirstWrap.push(readContainerSummary(store, repo.worktreeId));
        }
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(summaryAtFirstWrap).toEqual([undefined]);
  });

  it("rule 5: opened stays unsettled while Vitest creation is held and settles once released", async () => {
    const { host } = createFakeHost();
    const fakeVitest = createFakeVitest({ hold: true });
    onTestFinished(() => fakeVitest.release());

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: () => null,
    });

    // Rule 5 as a type: provider, runner and runnerGate exist only in `opened`'s resolved value.
    // @ts-expect-error provider is not on the RunnerAssembly handle
    void assembly.provider;
    // @ts-expect-error runner is not on the RunnerAssembly handle
    void assembly.runner;
    // @ts-expect-error runnerGate is not on the RunnerAssembly handle
    void assembly.runnerGate;

    let settled = false;
    void assembly.opened.then(
      () => {
        settled = true;
      },
      () => {
        settled = true;
      },
    );

    await Promise.race([fakeVitest.started, assembly.opened]);
    await delay(30);
    expect(settled).toBe(false);

    fakeVitest.release();
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(settled).toBe(true);
    expect(opened.loop.runner).toBeDefined();
    expect(opened.loop.runnerGate).toBeDefined();
  });

  it("rule 6: skips Vitest creation when dependencies await install, and opens once when installed", async () => {
    const awaiting = createFakeHost({
      repo: {
        files: {
          "package.json": `${JSON.stringify({
            name: "squeal-order-await-install",
            private: true,
            type: "module",
            dependencies: { "declared-not-installed": "1.0.0" },
          })}\n`,
        },
      },
    });
    const vitestAwaiting = createFakeVitest();
    const awaitingAssembly = assembleRunners(awaiting.host, {
      vitest: vitestAwaiting.create,
      remote: () => null,
    });
    await awaitingAssembly.opened;
    onTestFinished(() => awaitingAssembly.closeRunner());
    expect(vitestAwaiting.calls).toHaveLength(0);

    const installed = createFakeHost();
    const vitestInstalled = createFakeVitest();
    const installedAssembly = assembleRunners(installed.host, {
      vitest: vitestInstalled.create,
      remote: () => null,
    });
    await installedAssembly.opened;
    onTestFinished(() => installedAssembly.closeRunner());
    expect(vitestInstalled.calls).toHaveLength(1);
  });

  it("returns the handle before the remote is made, and every verb is a no-op before its part exists", async () => {
    const { host } = createFakeHost();
    const fakeVitest = createFakeVitest();
    let returned = false;
    let returnedBeforeRemote: boolean | null = null;
    const fakeRemote = createFakeRemote({
      onCreate: () => {
        returnedBeforeRemote = returned;
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    returned = true;

    expect(fakeRemote.getCounts().create).toBe(0);
    expect(assembly.beginExit()).toBeUndefined();
    expect(assembly.retryVitest()).toBeUndefined();
    expect(assembly.closeRunner()).toBeUndefined();
    expect(assembly.idleListing()).toBeUndefined();
    expect(assembly.reconcileContainers(DEFAULT_POLICY)).toBeUndefined();
    expect(assembly.sleepRemote()).toBeUndefined();
    expect(fakeRemote.getCounts().beginExit).toBe(0);

    await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(returnedBeforeRemote).toBe(true);
  });

  it("rejects opened when the build throws after remote creation, keeps beginExit live, and releases the remote once on closeRunner", async () => {
    const { host } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    const fakeVitest = createFakeVitest();
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
    });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });

    await expect(assembly.opened).rejects.toThrow("wrap boom");
    assembly.beginExit();
    expect(fakeRemote.getCounts().beginExit).toBe(1);
    const closing = assembly.closeRunner();
    expect(closing).toBeDefined();
    await closing;
    // Row 026-99: a build that throws after remote creation releases the remote once on closeRunner.
    expect(fakeRemote.getCounts().release).toBe(1);
  });
});
