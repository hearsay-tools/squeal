import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import {
  type AssemblyParts,
  assembleRunners,
} from "../../../src/core/daemon/runner-assembly/assemble.js";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { REPORT } from "../../runner-host/fake-channel.js";
import { until } from "../../runner-host/remote/lane-fixture.js";
import {
  fakeSshAt,
  type MockApi,
  mockAgent37Api,
} from "../../runner-host/remote/providers/agent37-api-mock.js";
import { servedHosts } from "../../runner-host/remote/share-fixture.js";
import { createFakeHost, createFakeRemote, createFakeVitest, UNIT_NODE_TEST } from "./host.js";

/*
 * Row 026-99 (spec 026 wave 35): a daemon start that fails after its remote
 * exists releases the remote's machine once through `closeRunner`, without
 * hiding the build's error, adding waits, or double-releasing when the
 * composite is held.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-failed-start-release-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let setupCounter = 0;

const calls = (api: MockApi) => api.calls.map((c) => `${c.method} ${c.path}`);

interface Agent37AssemblySetup {
  readonly api: MockApi;
  readonly env: NodeJS.ProcessEnv;
  readonly host: ReturnType<typeof createFakeHost>["host"];
  readonly remote: NonNullable<AssemblyParts["remote"]>;
  readonly started: string[];
  readonly getReleaseCalls: () => number;
}

/**
 * Real `createDaemonRemote` over the Agent37 mock API and fake `ssh` (as in
 * `test/runner-host/remote/daemon-lane-exit.test.ts`), behind a delegating
 * `parts.remote` whose second `wrap` (Vitest, after `node-test` started an
 * eager acquire) throws.
 */
async function agent37Setup(): Promise<Agent37AssemblySetup> {
  const dir = join(scratch, `s${++setupCounter}`);
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const ssh = fakeSshAt(dir);
  const node = join(ssh.bin, "remote-node");
  writeFileSync(node, `#!/bin/sh\necho ${process.version}\n`, { mode: 0o755 });
  const env: NodeJS.ProcessEnv = {
    XDG_CONFIG_HOME: join(dir, "xdg"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: `${ssh.bin}:${process.env.PATH ?? ""}`,
    AGENT37_API_KEY: "sk_test_failed_start_5d1e",
  };
  const { repo, host } = createFakeHost({
    policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    options: {
      runnerHost: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
      env,
    },
  });
  const realRoot = realpathSync(repo.root);
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      repositories: {
        [realRoot]: {
          provider: "agent37",
          providerConfig: {
            apiBaseUrl: api.url,
            node,
            cache: ".squeal-remote",
            bootstrap: "tree-sync",
          },
          runners: ["node-test", "vitest"],
          start: "eager",
        },
      },
    }),
  );
  const remoteRoot = join(dir, "remote", "root");
  mkdirSync(remoteRoot, { recursive: true });
  const started: string[] = [];
  const serve = servedHosts(
    realRoot,
    remoteRoot,
    () => async (files) => ({ ...REPORT, completedFiles: [...files] }),
    [],
  );
  let wraps = 0;
  let releaseCalls = 0;
  const remote: NonNullable<AssemblyParts["remote"]> = (options) => {
    const real = createDaemonRemote({
      ...options,
      startHost: async (hostOptions) => {
        started.push(hostOptions.runner);
        return serve(hostOptions);
      },
    });
    if (real === null) throw new Error("expected createDaemonRemote to return a remote");
    return {
      get dormancy() {
        return real.dormancy;
      },
      wrap: (spec) => {
        wraps += 1;
        if (wraps >= 2) throw new Error("later wrap boom");
        return real.wrap(spec);
      },
      sleepRemote: () => real.sleepRemote(),
      beginExit: () => real.beginExit(),
      release: () => {
        releaseCalls += 1;
        return real.release();
      },
    };
  };
  return { api, env, host, remote, started, getReleaseCalls: () => releaseCalls };
}

describe("failed-start remote release (row 026-99)", () => {
  it("aborts an in-flight acquire and deletes the instance it delivers when a later wrap throws", async () => {
    const s = await agent37Setup();
    let answer = () => {};
    s.api.beforeCreate = () =>
      new Promise<void>((resolve) => {
        answer = resolve;
      });
    onTestFinished(() => answer());

    const fakeVitest = createFakeVitest();
    const assembly = assembleRunners(s.host, {
      vitest: fakeVitest.create,
      remote: s.remote,
    });

    await expect(assembly.opened).rejects.toThrow("later wrap boom");
    await until(() => calls(s.api).includes("POST /v1/instances"));

    assembly.beginExit();
    const closing = assembly.closeRunner();
    // The create answers after exit began: release waits for the acquire and deletes the instance.
    answer();
    await closing;

    expect(calls(s.api)).toHaveLength(2);
    expect(calls(s.api)[0]).toBe("POST /v1/instances");
    expect(calls(s.api)[1]).toMatch(/^DELETE \/v1\/instances\/mock\d{6}$/);
    expect(s.api.instances.size).toBe(0);
    expect(readMachines(s.env).machines).toEqual([]);
    expect(s.started).toEqual([]);
    expect(s.getReleaseCalls()).toBe(1);
  });

  it("puts an already-acquired machine to sleep and detaches it when a later wrap throws", async () => {
    const s = await agent37Setup();
    const fakeVitest = createFakeVitest();
    const assembly = assembleRunners(s.host, {
      vitest: fakeVitest.create,
      remote: s.remote,
    });

    await expect(assembly.opened).rejects.toThrow("later wrap boom");
    await until(() => s.started.length === 1);
    const [id] = [...s.api.instances.keys()];
    expect(id).toBeDefined();

    assembly.beginExit();
    await assembly.closeRunner();

    expect(s.api.instances.get(id ?? "")).toBe("sleeping");
    expect(calls(s.api).filter((c) => c.startsWith("DELETE"))).toEqual([]);
    expect(calls(s.api)).toContain(`POST /v1/instances/${id}/sleep`);
    expect(calls(s.api).filter((c) => c === `POST /v1/instances/${id}/sleep`)).toHaveLength(1);
    expect(readMachines(s.env).machines.map((m) => m.status)).toEqual(["detached"]);
    expect(s.getReleaseCalls()).toBe(1);
  });

  it("keeps opened rejecting with the build error and returns the release promise unchanged when release rejects or never settles", async () => {
    const rejecting = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    const releaseError = new Error("release boom");
    let rejectedPromise: Promise<void> | null = null;
    const rejectingRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("build wrap boom");
      },
      onRelease: () => {
        rejectedPromise = Promise.reject(releaseError);
        return rejectedPromise;
      },
    });
    const rejectingAssembly = assembleRunners(rejecting.host, {
      vitest: createFakeVitest().create,
      remote: rejectingRemote.factory,
    });

    await expect(rejectingAssembly.opened).rejects.toThrow("build wrap boom");
    const closingRejected = rejectingAssembly.closeRunner();
    expect(closingRejected).toBe(rejectedPromise);
    await expect(closingRejected).rejects.toBe(releaseError);
    expect(rejectingRemote.getCounts().release).toBe(1);

    const hanging = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    const neverSettles = new Promise<void>(() => {});
    const hangingRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("build wrap boom 2");
      },
      onRelease: () => neverSettles,
    });
    const hangingAssembly = assembleRunners(hanging.host, {
      vitest: createFakeVitest().create,
      remote: hangingRemote.factory,
    });

    await expect(hangingAssembly.opened).rejects.toThrow("build wrap boom 2");
    const closingHanging = hangingAssembly.closeRunner();
    expect(closingHanging).toBe(neverSettles);
    expect(hangingRemote.getCounts().release).toBe(1);
    const raced = await Promise.race([
      closingHanging?.then(() => "settled") ?? Promise.resolve("undefined"),
      Promise.resolve("pending"),
    ]);
    expect(raced).toBe("pending");
  });

  it("releases the remote once when beginExit is followed by two closeRunner calls on a failed build", async () => {
    const { host } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    let resolveRelease = () => {};
    const pendingRelease = new Promise<void>((resolve) => {
      resolveRelease = resolve;
    });
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => pendingRelease,
    });

    const assembly = assembleRunners(host, {
      vitest: createFakeVitest().create,
      remote: fakeRemote.factory,
    });

    await expect(assembly.opened).rejects.toThrow("wrap boom");
    assembly.beginExit();
    const first = assembly.closeRunner();
    const second = assembly.closeRunner();
    expect(first).toBe(pendingRelease);
    expect(second).toBe(first);

    resolveRelease();
    await Promise.all([first, second]);

    const after = assembly.closeRunner();
    expect(after).toBe(first);
    await after;

    expect(fakeRemote.getCounts().beginExit).toBe(1);
    expect(fakeRemote.getCounts().release).toBe(1);
  });

  it("releases the remote once through the composite close when an open rejects with the composite held", async () => {
    let compositeCloses = 0;
    const { repo, host } = createFakeHost({
      overrides: {
        trackRuns: (runner) => {
          // Force `awaitsInstall(root)` in `openedAtStart` to reject with ELOOP right after
          // `runnerSlot = runner` holds the composite.
          const manifestPath = join(repo.root, "package.json");
          rmSync(manifestPath, { force: true });
          symlinkSync(manifestPath, manifestPath);
          const originalClose = runner.close.bind(runner);
          runner.close = async () => {
            compositeCloses += 1;
            await originalClose();
          };
          return runner;
        },
      },
    });
    const fakeVitest = createFakeVitest();
    const fakeRemote = createFakeRemote();

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });

    await expect(assembly.opened).rejects.toMatchObject({ code: "ELOOP" });
    await assembly.closeRunner();

    expect(compositeCloses).toBe(1);
    expect(fakeRemote.getCounts().beginExit).toBe(1);
    expect(fakeRemote.getCounts().release).toBe(1);
    expect(fakeRemote.events.slice(-2)).toEqual(["beginExit", "release"]);
  });
});
