import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { coreEnvironmentInputs } from "../../../src/core/keys/environment.js";
import type { RemoteHost } from "../../../src/core/runner-host/remote/connect.js";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import { blobsAt } from "../../../src/core/runner-host/remote/lane-compare.js";
import type { VerifiedPool } from "../../../src/core/runner-host/remote/machine-record.js";
import type { MachineCore } from "../../../src/core/runner-host/remote/remote-key.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import type { RunnerAdapter, RunnerEnvironment } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { REPORT } from "../fake-channel.js";

/*
 * Spec 026 D26.1 (row 026-65): `createDaemonRemote` passes a lane's
 * verified machine up with the pool it is recorded for: a legacy entry's
 * `remote.json` key, or a named pool's name, with the settings that decide
 * the machine.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-daemon-verified-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const REF: TestFileRef = { project: "", path: "test/a.test.ts" };
const ENV: RunnerEnvironment = {
  project: "",
  runnerName: "vitest",
  runnerVersion: "5.0.3",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: ["vitest.config.ts"],
};
const LOCAL_NODE = coreEnvironmentInputs({
  squealVersion: "0.1.679",
  installedDependencies: "none",
  allowlist: [],
}).nodeVersion;
const REMOTE: MachineCore = { nodeVersion: LOCAL_NODE, platform: "freebsd", arch: "riscv64" };
const START = {
  options: { childEnv: {} },
  policy: () => ({
    observe: false,
    exclude: [],
    excludeProjects: [],
    coverage: false,
    coverageChildren: false,
  }),
};

let seq = 0;

function fixtureRepo(): AbsolutePath {
  const root = join(scratch, `repo-${++seq}`) as AbsolutePath;
  mkdirSync(join(root, "test"), { recursive: true });
  writeFileSync(join(root, "vitest.config.ts"), "export default {};\n");
  writeFileSync(join(root, "test/a.test.ts"), "export const a = 1;\n");
  const git = (args: string[]) => execFileSync("git", args, { cwd: root });
  git(["init", "-q", "-b", "main"]);
  git(["config", "user.email", "t@example.com"]);
  git(["config", "user.name", "t"]);
  git(["add", "-A"]);
  git(["commit", "-qm", "init"]);
  return root;
}

function fakeAdapter(): RunnerAdapter {
  return {
    name: "vitest",
    adapterVersion: "1",
    traits: NO_TRAITS,
    testFiles: async () => [REF],
    environment: async () => [ENV],
    affected: async () => ({ direct: [], transitive: [] }),
    closure: async (file) => ({ testFile: file, paths: [file.path] }),
    enumerate: async () => [],
    invalidate: async () => ({ recreatedProjects: [] }),
    run: async (files) => ({ ...REPORT, completedFiles: [...files] }),
    close: async () => {},
  };
}

function fakeHost(root: AbsolutePath): RemoteHost {
  return {
    adapter: fakeAdapter(),
    node: REMOTE.nodeVersion,
    coreEnvironment: async () => ({ ...REMOTE, installedDependencies: "none", env: {} }),
    blobs: async (paths) => blobsAt(root, paths),
    admit: async (ask) => ({ grant: ask.want }),
    install: async () => ({ ran: false, command: null }),
  };
}

/** What `onVerifiedMachine` was told over one planning call of `root`'s remote under `settings`. */
async function toldUnder(
  root: AbsolutePath,
  settings: Record<string, unknown>,
): Promise<[VerifiedPool, MachineCore][]> {
  const home = join(scratch, `cfg-${++seq}`);
  mkdirSync(join(home, "squeal"), { recursive: true });
  writeFileSync(join(home, "squeal", "remote.json"), JSON.stringify(settings));
  const told: [VerifiedPool, MachineCore][] = [];
  const notes: { topic: string; text: string }[] = [];
  const remote = createDaemonRemote({
    root,
    commonDir: join(root, ".git") as AbsolutePath,
    version: "0.1.679",
    launch: { execPath: process.execPath, execArgv: [], cli: join(scratch, "cli.mjs") },
    policy: () => DEFAULT_POLICY,
    note: (text, topic) => notes.push({ topic, text }),
    lastNote: (topic) => notes.findLast((n) => n.topic === topic)?.text,
    log: () => {},
    env: { ...process.env, XDG_CONFIG_HOME: home, XDG_STATE_HOME: home, HOME: home },
    daemonLive: () => "alive",
    startHost: async () => fakeHost(root),
    onVerifiedMachine: (pool, machine) => told.push([pool, machine]),
  });
  if (remote === null) throw new Error("expected daemon remote");
  const wrapped = remote.wrap({ runner: "vitest", local: fakeAdapter(), start: START });
  try {
    await wrapped.environment();
  } finally {
    remote.beginExit();
    await wrapped.close();
    await remote.release();
  }
  return told;
}

const LANE = {
  target: "box",
  lanes: "all",
  planning: "remote",
  start: "eager",
  environmentMode: "remote-key",
};

describe("the daemon's remote passes the verified machine up (026 D26.1)", () => {
  it("names a legacy entry's pool by its remote.json key", async () => {
    const root = fixtureRepo();
    const told = await toldUnder(root, { repositories: { [root]: LANE } });
    expect(told).toEqual([
      [
        {
          name: root,
          provider: "ssh",
          target: "box",
          node: "node",
          providerConfig: { target: "box", node: "node", cache: ".squeal-remote" },
        },
        REMOTE,
      ],
    ]);
  });

  it("names a stack's pool by its name", async () => {
    const root = fixtureRepo();
    const { start: _, ...pool } = LANE;
    const told = await toldUnder(root, {
      pools: { eu: pool },
      repositories: { [root]: { stack: ["eu"], start: "eager" } },
    });
    expect(told.map(([p, machine]) => [p.name, p.target, machine])).toEqual([
      ["eu", "box", REMOTE],
    ]);
  });
});
