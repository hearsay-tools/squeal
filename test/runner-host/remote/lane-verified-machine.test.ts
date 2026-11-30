import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { coreEnvironmentInputs } from "../../../src/core/keys/environment.js";
import type { RemoteHost } from "../../../src/core/runner-host/remote/connect.js";
import { withRemoteLane } from "../../../src/core/runner-host/remote/lane.js";
import { blobsAt } from "../../../src/core/runner-host/remote/lane-compare.js";
import type { MachineCore } from "../../../src/core/runner-host/remote/remote-key.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunnerAdapter, RunnerEnvironment } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { REPORT } from "../fake-channel.js";

/*
 * Spec 026 D26.1 (row 026-65): when a connect's environment check passes
 * under `"remote-key"`, the lane tells `onVerified` the remote's
 * `{ nodeVersion, platform, arch }`; never under `"match-local"`, and never
 * when the check fails.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-lane-verified-"));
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

function fakeHost(root: AbsolutePath, machine: MachineCore): RemoteHost {
  return {
    adapter: fakeAdapter(),
    node: machine.nodeVersion,
    coreEnvironment: async () => ({ ...machine, installedDependencies: "none", env: {} }),
    blobs: async (paths) => blobsAt(root, paths),
    admit: async (ask) => ({ grant: ask.want }),
    install: async () => ({ ran: false, command: null }),
  };
}

/** The machines `onVerified` was told of over a planning call and a run of a lane on `machine`. */
async function verifiedOver(
  mode: "match-local" | "remote-key",
  machine: MachineCore,
): Promise<MachineCore[]> {
  const root = fixtureRepo();
  const told: MachineCore[] = [];
  const lane = withRemoteLane({
    target: "box",
    whenLost: "local",
    planning: "remote",
    environmentMode: mode,
    root,
    version: "0.1.679",
    local: fakeAdapter(),
    connect: async () => fakeHost(root, machine),
    allowlist: () => [],
    status: () => {},
    log: () => {},
    awaitConnect: true,
    onVerified: (core) => told.push(core),
  });
  try {
    await lane.environment();
    await lane.run([REF], {
      runId: `run-${++seq}`,
      background: true,
      logDir: join(scratch, `logs-${seq}`) as AbsolutePath,
      workers: 1,
      timeoutMs: 30_000,
    });
  } finally {
    await lane.close();
  }
  return told;
}

describe("the lane tells the machine it verified (026 D26.1)", () => {
  it("tells the remote's Node, platform and arch once per connect when its check passes under remote-key", async () => {
    // The run checks the environment again on the same host: told once.
    expect(await verifiedOver("remote-key", REMOTE)).toEqual([REMOTE]);
  });

  it("tells nothing under match-local", async () => {
    const here: MachineCore = {
      nodeVersion: LOCAL_NODE,
      platform: process.platform,
      arch: process.arch,
    };
    expect(await verifiedOver("match-local", here)).toEqual([]);
  });

  it("tells nothing when the check fails", async () => {
    // No Node pin in the fixture: another Node than this side's is refused (D10.2).
    const other = { ...REMOTE, nodeVersion: "v0.0.1" };
    expect(await verifiedOver("remote-key", other)).toEqual([]);
  });
});
