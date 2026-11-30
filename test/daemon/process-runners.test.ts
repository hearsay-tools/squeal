import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { rootStatOf } from "../../src/cli/runner-host.js";
import {
  createJestRunnerSet,
  createJestRunners,
  jestCacheDir,
} from "../../src/core/daemon/jest-runners.js";
import {
  createNodeTestRunnerSet,
  createNodeTestRunners,
  localNodeTestAdapter,
  type RemoteWrap,
} from "../../src/core/daemon/node-test-runners.js";
import { createListedRunnerSets, NO_VITEST_POLICY } from "../../src/core/daemon/process-runners.js";
import {
  createPytestRunnerSet,
  createPytestRunners,
  pytestCacheDir,
} from "../../src/core/daemon/pytest-runners.js";
import type { RecoveringRunner } from "../../src/core/daemon/runner.js";
import type { DockerCli } from "../../src/core/runner-host/container/docker.js";
import {
  type ContainerWiring,
  containerPaths,
  containerWorkDirs,
} from "../../src/core/runner-host/container/index.js";
import {
  createHostedJest,
  createHostedNodeTest,
  createHostedPytest,
  type ProcessHost,
} from "../../src/core/runner-host/process-host.js";
import {
  type HostStart,
  MARKER,
  RUNNER_HOST_PROTOCOL,
} from "../../src/core/runner-host/protocol.js";
import type { LaneSpec } from "../../src/core/runner-host/remote/daemon-lane.js";
import type { AbsolutePath, ProjectName } from "../../src/core/types/common.js";
import { DEFAULT_POLICY, type Policy, type PytestProject } from "../../src/core/types/policy.js";
import type { JestProject } from "../../src/core/types/policy-jest.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { JEST_ADAPTER_VERSION } from "../../src/runners/jest/version.js";
import { NODE_TEST_ADAPTER_VERSION } from "../../src/runners/node-test/version.js";
import { PYTEST_ADAPTER_VERSION } from "../../src/runners/pytest/version.js";
import { fakeAdapter, inProcessHost } from "../runner-host/fake-channel.js";

/*
 * Row 011-451: pins what each listed kind's daemon runner-set builder gives
 * (lane/name, adapterVersion, traits, container guard, remote wrap, local
 * host start options, and node:test's `opened` and `localNodeTestAdapter`
 * start signal). Must pass unchanged before and after `process-runners.ts`.
 */

const dirs: string[] = [];
const runners: RunnerAdapter[] = [];

afterEach(async () => {
  for (const runner of runners.splice(0)) await runner.close();
  vi.unstubAllEnvs();
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function temp(prefix: string): AbsolutePath {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), prefix)));
  dirs.push(dir);
  return dir as AbsolutePath;
}

const NODE_PROJECT = {
  name: "nt-app",
  cwd: "nt",
  argv: [] as readonly string[],
  env: {},
  include: ["*.test.mjs"],
};

const PYTEST_PROJECT: PytestProject = {
  name: "py-app",
  cwd: "py",
  args: [],
  env: {},
  include: ["test_*.py"],
  batchSize: 3,
};

const JEST_PROJECT: JestProject = {
  name: "jest-app",
  cwd: "js",
  config: "jest.config.js",
  args: [],
  env: {},
  include: ["*.test.js"],
  exclude: [],
  batchSize: 4,
};

const FAKE_HOST_SCRIPT = `
import { appendFileSync } from "node:fs";
import { createInterface } from "node:readline";
const MARKER = ${JSON.stringify(MARKER)};
const PROTOCOL = ${JSON.stringify(RUNNER_HOST_PROTOCOL)};
const capture = process.env.CAPTURE_FILE;
const hang = process.env.HANG_START === "1";
const rl = createInterface({ input: process.stdin });
rl.on("line", (line) => {
  const at = line.indexOf(MARKER);
  if (at === -1) return;
  const msg = JSON.parse(line.slice(at + MARKER.length));
  if (msg.id === undefined) return;
  if (msg.m === "start") {
    const start = msg.a[0];
    if (capture) appendFileSync(capture, JSON.stringify({ argv: process.argv.slice(2), start }) + "\\n");
    if (hang) return;
    process.stdout.write(MARKER + JSON.stringify({
      id: msg.id,
      r: {
        protocol: PROTOCOL,
        version: start.version,
        host: { pid: process.pid, nodeVersion: "v22.19.0", platform: process.platform, arch: process.arch },
        adapter: { name: start.runner, adapterVersion: "fake", focuses: false, members: [] },
        values: { widths: null, omittedTestFiles: 0 },
      },
    }) + "\\n");
    return;
  }
  const value = msg.m === "testFiles" ? [] : null;
  process.stdout.write(MARKER + JSON.stringify({ id: msg.id, r: value }) + "\\n");
});
`;

function fakeProcessHost(hang = false): {
  host: ProcessHost;
  captured: () => { argv: string[]; start: HostStart }[];
} {
  const dir = temp("squeal-pr-host-");
  const cli = join(dir, "fake-host.mjs");
  const captureFile = join(dir, "captured.jsonl");
  writeFileSync(cli, FAKE_HOST_SCRIPT);
  return {
    host: {
      launch: { execPath: process.execPath, execArgv: [], cli },
      version: "0.0.0-test",
      env: { ...process.env, CAPTURE_FILE: captureFile, ...(hang ? { HANG_START: "1" } : {}) },
      deadlines: { startMs: 5_000, callMs: 5_000 },
    },
    captured: () =>
      readFileSync(captureFile, "utf8")
        .trim()
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line) as { argv: string[]; start: HostStart }),
  };
}

function fakeContainerWiring(root: AbsolutePath): {
  wiring: ContainerWiring;
  starts: HostStart[];
} {
  const starts: HostStart[] = [];
  const cli: DockerCli = {
    imageInspect: async () => ({
      id: "sha256:img",
      repoDigests: [],
      env: [],
      architecture: "amd64",
      os: "linux",
    }),
    runIdle: async () => "c1",
    execSyncText: async (_id, argv) => {
      if (argv[1] === "-p") return { code: 0, stdout: "22.19.0\n", stderr: "" };
      if (argv[1] === "-e") return { code: 0, stdout: "v22.19.0 linux x64", stderr: "" };
      return { code: 0, stdout: "none\n", stderr: "" };
    },
    spawnExec: () => {
      throw new Error("uses openChannel");
    },
    psManaged: async () => [],
    removeManaged: async () => true,
  };
  return {
    starts,
    wiring: {
      containers: () => ({
        box: {
          image: "img:1",
          keyMode: "build-content",
          dockerfileInputs: [],
          dependencyServices: [],
          env: {},
        },
      }),
      worktreeId: "wt-pr",
      bundleDir: temp("squeal-pr-bundle-"),
      squealCliPath: "/bundle/cli.mjs",
      stateDir: temp("squeal-pr-cstate-"),
      logRoot: temp("squeal-pr-clogs-"),
      commonDir: root,
      version: "0.0.0-test",
      manager: { cli, pid: 42, user: { uid: 1, gid: 1 } },
      openChannel: () =>
        inProcessHost(
          async (start) => {
            starts.push(start);
            return fakeAdapter({ name: start.runner });
          },
          "0.0.0-test",
          { rootStat: () => rootStatOf(root) },
        ).channel,
    },
  };
}

function captureRemote(): { wrap: RemoteWrap; specs: LaneSpec<RunnerAdapter>[] } {
  const specs: LaneSpec<RunnerAdapter>[] = [];
  const wrap: RemoteWrap = (spec) => {
    specs.push(spec);
    return spec.local;
  };
  return { wrap, specs };
}

describe("daemon runner-set builders for listed kinds (row 011-451)", () => {
  it("gives each kind its adapter name, version and traits", () => {
    const root = "/repo" as AbsolutePath;
    const stateDir = "/repo/.git/squeal" as AbsolutePath;
    const tempDir = "/tmp/squeal" as AbsolutePath;
    const base = { root, tempDir, tierSize: () => 5, note: () => {} };

    const [nt] = createNodeTestRunnerSet(() => [NODE_PROJECT], base).members();
    const [py] = createPytestRunnerSet(() => [PYTEST_PROJECT], { ...base, stateDir }).members();
    const [js] = createJestRunnerSet(() => [JEST_PROJECT], {
      ...base,
      stateDir,
      observe: () => true,
    }).members();
    if (!nt || !py || !js) throw new Error("expected all three runners");

    expect(nt.name).toBe("node-test");
    expect(nt.adapterVersion).toBe(NODE_TEST_ADAPTER_VERSION);
    expect(nt.traits.tierWidth({ project: "nt-app", path: "nt/a.test.mjs" }, 10)).toBe(5);
    expect(nt.traits.focuses({ project: "nt-app", path: "nt/a.test.mjs" })).toBe(false);

    expect(py.name).toBe("pytest");
    expect(py.adapterVersion).toBe(PYTEST_ADAPTER_VERSION);
    expect(py.traits.tierWidth({ project: "py-app", path: "py/test_a.py" }, 10)).toBe(5);
    expect(py.traits.backlogSlot({ project: "py-app", path: "py/test_a.py" })).toBe(3);
    expect(py.traits.focuses({ project: "py-app", path: "py/test_a.py" })).toBe(true);

    expect(js.name).toBe("jest");
    expect(js.adapterVersion).toBe(JEST_ADAPTER_VERSION);
    expect(js.traits.tierWidth({ project: "jest-app", path: "js/a.test.js" }, 10)).toBe(5);
    expect(js.traits.backlogSlot({ project: "jest-app", path: "js/a.test.js" })).toBe(4);
    expect(js.traits.focuses({ project: "jest-app", path: "js/a.test.js" })).toBe(false);
  });

  it("wraps each kind for remote with its runner, name and start options", () => {
    const root = "/repo" as AbsolutePath;
    const stateDir = "/repo/.git/squeal" as AbsolutePath;
    const tempDir = "/tmp/squeal" as AbsolutePath;
    const { wrap, specs } = captureRemote();
    const note = () => {};
    const base = {
      root,
      tempDir,
      childEnv: { MARK: "1" },
      tierSize: () => 3,
      note,
      remote: wrap,
    };

    const [nt] = createNodeTestRunners([NODE_PROJECT], {
      ...base,
      inputs: () => ({ "*": ["env.txt"] }),
    });
    const [py] = createPytestRunners([PYTEST_PROJECT], {
      ...base,
      stateDir,
      latestNote: (topic) => (topic === "pytest-environment:py-app" ? "prev-note" : undefined),
    });
    const [js] = createJestRunners([JEST_PROJECT], {
      ...base,
      stateDir,
      observe: () => false,
      coverage: { enabled: () => true, collected: () => {} },
    });

    expect(specs.map((s) => [s.runner, s.name, s.local])).toEqual([
      ["node-test", "node-test nt-app", nt],
      ["pytest", "pytest py-app", py],
      ["jest", "jest jest-app", js],
    ]);
    const [ntSpec, pySpec, jsSpec] = specs;
    if (!ntSpec || !pySpec || !jsSpec) throw new Error("expected three remote specs");

    expect(ntSpec.start.options).toEqual({
      childEnv: { MARK: "1" },
      process: { project: NODE_PROJECT, tempDir },
    });
    expect(ntSpec.start.policy()).toEqual({
      ...NO_VITEST_POLICY,
      tierSize: 3,
      inputs: { "*": ["env.txt"] },
    });
    expect(ntSpec.start.note).toBe(note);

    expect(pySpec.start.options).toEqual({
      childEnv: { MARK: "1" },
      process: {
        project: PYTEST_PROJECT,
        tempDir,
        cacheDir: pytestCacheDir(stateDir, root, "py-app" as ProjectName),
        latestNotes: { "pytest-environment:py-app": "prev-note" },
      },
    });
    expect(pySpec.start.policy()).toEqual({ ...NO_VITEST_POLICY, tierSize: 3 });
    expect(pySpec.start.note).toBe(note);

    expect(jsSpec.start.options).toEqual({
      childEnv: { MARK: "1" },
      process: {
        project: JEST_PROJECT,
        tempDir,
        cacheDir: jestCacheDir(stateDir, root, "jest-app" as ProjectName),
        coverage: true,
      },
    });
    expect(jsSpec.start.policy()).toEqual({
      ...NO_VITEST_POLICY,
      observe: false,
      coverage: true,
      tierSize: 3,
    });
    expect(jsSpec.start.note).toBe(note);
  });

  it("guards container projects for all three kinds with each kind's container start", async () => {
    const root = temp("squeal-pr-root-");
    const config = temp("squeal-pr-xdg-");
    vi.stubEnv("XDG_CONFIG_HOME", config);
    mkdirSync(join(config, "squeal"), { recursive: true });
    writeFileSync(
      join(config, "squeal", "containers.json"),
      JSON.stringify({ allow: { [root]: { enabled: true, targets: ["box"] } } }),
    );
    const { wiring, starts } = fakeContainerWiring(root);
    const { wrap, specs } = captureRemote();
    const stateDir = temp("squeal-pr-state-");
    const tempDir = temp("squeal-pr-tmp-");
    const base = {
      root,
      tempDir,
      childEnv: { MARK: "c" },
      tierSize: () => 2,
      note: () => {},
      remote: wrap,
      containers: wiring,
    };

    const ntBox = { ...NODE_PROJECT, container: "box" };
    const pyBox: PytestProject = { ...PYTEST_PROJECT, container: "box" };
    const jsBox: JestProject = { ...JEST_PROJECT, container: "box" };

    const built: RecoveringRunner[] = [
      ...createNodeTestRunners([ntBox], { ...base, inputs: () => ({ "*": ["in.txt"] }) }),
      ...createPytestRunners([pyBox], {
        ...base,
        stateDir,
        latestNote: (topic) => (topic === "pytest-environment:py-app" ? "stored" : undefined),
      }),
      ...createJestRunners([jsBox], {
        ...base,
        stateDir,
        observe: () => true,
        coverage: { enabled: () => true, collected: () => {} },
      }),
    ];
    runners.push(...built);

    // Container projects are never offered to remote.
    expect(specs).toEqual([]);
    expect(built.map((r) => r.name)).toEqual(["node-test", "pytest", "jest"]);

    for (const runner of built) await runner.testFiles();

    const [ntStart, pyStart, jsStart] = starts;
    if (!ntStart || !pyStart || !jsStart) throw new Error("expected three container starts");

    const paths = containerPaths(wiring, root);
    const ntDirs = containerWorkDirs(paths, ntBox.name);
    const pyDirs = containerWorkDirs(paths, pyBox.name);
    const jsDirs = containerWorkDirs(paths, jsBox.name);

    expect(ntStart).toMatchObject({
      runner: "node-test",
      options: { childEnv: { MARK: "c" }, process: { project: ntBox, tempDir: ntDirs.tempDir } },
      policy: { ...NO_VITEST_POLICY, tierSize: 2, inputs: { "*": ["in.txt"] } },
    });
    expect(ntStart.options.process?.cacheDir).toBeUndefined();
    expect(ntStart.options.process?.coverage).toBeUndefined();

    expect(pyStart).toMatchObject({
      runner: "pytest",
      options: {
        childEnv: { MARK: "c" },
        process: {
          project: pyBox,
          tempDir: pyDirs.tempDir,
          cacheDir: pyDirs.cacheDir,
          latestNotes: { "pytest-environment:py-app": "stored" },
        },
      },
      policy: { ...NO_VITEST_POLICY, tierSize: 2 },
    });

    expect(jsStart).toMatchObject({
      runner: "jest",
      options: {
        childEnv: { MARK: "c" },
        process: { project: jsBox, tempDir: jsDirs.tempDir, cacheDir: jsDirs.cacheDir },
      },
      policy: { ...NO_VITEST_POLICY, observe: true, tierSize: 2 },
    });
    expect(jsStart.options.process?.coverage).toBeUndefined();
  });

  it("starts local runner hosts with each kind's host start options", async () => {
    const root = temp("squeal-pr-local-");
    const stateDir = temp("squeal-pr-lstate-");
    const tempDir = temp("squeal-pr-ltmp-");
    const { host, captured } = fakeProcessHost();
    const base = {
      root,
      tempDir,
      childEnv: { MARK: "h" },
      tierSize: () => 4,
      note: () => {},
      host,
    };

    const built: RecoveringRunner[] = [
      ...createNodeTestRunners([NODE_PROJECT], {
        ...base,
        inputs: () => ({ "*": ["cfg"] }),
        coverage: { enabled: () => true, children: () => true, collected: () => {} },
      }),
      ...createPytestRunners([PYTEST_PROJECT], {
        ...base,
        stateDir,
        latestNote: (topic) => (topic === "pytest-environment:py-app" ? "old" : undefined),
      }),
      ...createJestRunners([JEST_PROJECT], {
        ...base,
        stateDir,
        observe: () => false,
        coverage: { enabled: () => true, collected: () => {} },
      }),
    ];
    runners.push(...built);

    for (const runner of built) await runner.testFiles();

    const starts = captured();
    const [ntHost, pyHost, jsHost] = starts;
    if (!ntHost || !pyHost || !jsHost) throw new Error("expected three host starts");
    expect(starts.map((entry) => entry.start.runner)).toEqual(["node-test", "pytest", "jest"]);

    expect(ntHost.start.options).toEqual({
      childEnv: { MARK: "h" },
      process: { project: NODE_PROJECT, tempDir, coverage: true },
    });
    expect(ntHost.start.policy).toEqual({
      ...NO_VITEST_POLICY,
      coverage: true,
      coverageChildren: true,
      tierSize: 4,
      inputs: { "*": ["cfg"] },
    });

    expect(pyHost.start.options).toEqual({
      childEnv: { MARK: "h" },
      process: {
        project: PYTEST_PROJECT,
        tempDir,
        cacheDir: pytestCacheDir(stateDir, root, "py-app" as ProjectName),
        latestNotes: { "pytest-environment:py-app": "old" },
      },
    });
    expect(pyHost.start.policy).toEqual({ ...NO_VITEST_POLICY, tierSize: 4 });

    expect(jsHost.start.options).toEqual({
      childEnv: { MARK: "h" },
      process: {
        project: JEST_PROJECT,
        tempDir,
        cacheDir: jestCacheDir(stateDir, root, "jest-app" as ProjectName),
        coverage: true,
      },
    });
    expect(jsHost.start.policy).toEqual({
      ...NO_VITEST_POLICY,
      observe: false,
      coverage: true,
      tierSize: 4,
    });
  });

  it("keeps opened (prepare filter) and localNodeTestAdapter start signal on node:test alone", async () => {
    const root = temp("squeal-pr-nt-");
    const tempDir = temp("squeal-pr-nt-tmp-");
    const notes: string[] = [];
    const prepared = {
      ...NODE_PROJECT,
      name: "needs-build",
      prepare: { command: ["node", "build.mjs"] },
    };
    const set = createNodeTestRunnerSet(() => [NODE_PROJECT, prepared], {
      root,
      tempDir,
      tierSize: () => 2,
      note: (text) => notes.push(text),
    });
    expect(set.members()).toHaveLength(1);
    expect(notes).toEqual([
      'node-test project "needs-build" has a prepare command, so Squeal does not run its tests in the background; squeal code --base runs the prepare, then them',
    ]);

    // localNodeTestAdapter passes the start signal (0.1.680); pytest and Jest hosts take no signal.
    const { host } = fakeProcessHost(true);
    const controller = new AbortController();
    const pending = localNodeTestAdapter(
      NODE_PROJECT,
      { root, tempDir, tierSize: () => 2, note: () => {}, host },
      controller.signal,
    );
    controller.abort(new Error("aborted start"));
    await expect(pending).rejects.toThrow(/aborted|stopped/i);

    expect(createHostedNodeTest.length).toBe(4);
    expect(createHostedPytest.length).toBe(3);
    expect(createHostedJest.length).toBe(3);
  });

  it("builds one live runner set per listed kind in KINDS order and reconciles newly added kinds", () => {
    const root = "/repo" as AbsolutePath;
    const stateDir = "/repo/.git/squeal" as AbsolutePath;
    const tempDir = "/tmp/squeal" as AbsolutePath;
    const base = { root, tempDir, tierSize: () => 2, note: () => {} };
    const order: string[] = [];
    let policy: Policy = DEFAULT_POLICY;

    const sets = createListedRunnerSets(() => policy, {
      "node-test": (projects) => {
        order.push("node-test");
        return createNodeTestRunnerSet(projects, base);
      },
      pytest: (projects) => {
        order.push("pytest");
        return createPytestRunnerSet(projects, { ...base, stateDir });
      },
      jest: (projects) => {
        order.push("jest");
        return createJestRunnerSet(projects, { ...base, stateDir, observe: () => true });
      },
    });

    expect(order).toEqual(["node-test", "pytest", "jest"]);
    expect(sets.flatMap((s) => s.members())).toEqual([]);

    policy = { ...DEFAULT_POLICY, pytest: [PYTEST_PROJECT], jest: [JEST_PROJECT] };
    const reconciled = sets.map((s) => s.reconcile().projects);
    expect(reconciled).toEqual([[], ["py-app"], ["jest-app"]]);
    expect(sets.flatMap((s) => s.members().map((r) => r.name))).toEqual(["pytest", "jest"]);
  });
});
