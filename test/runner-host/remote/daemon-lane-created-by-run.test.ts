import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished, vi } from "vitest";
import type { RemoteLaneOptions } from "../../../src/core/runner-host/remote/lane.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { REPORT } from "../fake-channel.js";

/*
 * Row 026-113 (spec 026 D28.3): the daemon's remote lane hands each file's
 * `createdByRun` runtime files to the lane it builds, which asks the remote
 * to check them there (`lane-created-by-run.test.ts`).
 */

const built = vi.hoisted(() => ({ options: [] as RemoteLaneOptions[] }));

vi.mock("../../../src/core/runner-host/remote/lane.js", async () => {
  const actual = await vi.importActual<
    typeof import("../../../src/core/runner-host/remote/lane.js")
  >("../../../src/core/runner-host/remote/lane.js");
  return {
    ...actual,
    withRemoteLane: (options: RemoteLaneOptions) => {
      built.options.push(options);
      return actual.withRemoteLane(options);
    },
  };
});

const { withDaemonRemoteLane } = await import(
  "../../../src/core/runner-host/remote/daemon-lane.js"
);
const { remoteSettingsPath } = await import("../../../src/core/runner-host/remote/settings.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-daemon-lane-created-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const vitest: RunnerAdapter = {
  name: "vitest",
  adapterVersion: "1",
  traits: NO_TRAITS,
  invalidate: async () => ({ recreatedProjects: [] }),
  affected: async () => ({ direct: [], transitive: [] }),
  closure: async (testFile) => ({ testFile, paths: [] }),
  enumerate: async () => [],
  testFiles: async () => [],
  environment: async () => [],
  run: async () => REPORT,
  close: async () => {},
};

describe("the daemon's remote lane and createdByRun (row 026-113)", () => {
  it("hands the lane each file's createdByRun runtime files", async () => {
    const root = join(scratch, "repo");
    mkdirSync(root, { recursive: true });
    execFileSync("git", ["init", "-q", root]);
    const real = realpathSync(root);
    const env = {
      XDG_CONFIG_HOME: join(scratch, "xdg"),
      HOME: join(scratch, "home"),
      PATH: process.env.PATH,
    };
    mkdirSync(join(scratch, "xdg", "squeal"), { recursive: true });
    writeFileSync(
      remoteSettingsPath(env),
      JSON.stringify({ repositories: { [real]: { target: "build-box", whenLost: "not-run" } } }),
    );
    const createdByRun = (file: TestFileRef) =>
      file.path === "test/a.test.ts" ? [".runtime/port.json"] : [];
    const adapter = withDaemonRemoteLane({
      root: real,
      commonDir: join(real, ".git"),
      version: "0.0.0-test",
      launch: { execPath: process.execPath, execArgv: [], cli: join(scratch, "no-bundle.mjs") },
      policy: () => DEFAULT_POLICY,
      vitest,
      vitestOptions: { root: real },
      note: () => {},
      lastNote: () => undefined,
      log: () => {},
      env,
      createdByRun,
    });
    onTestFinished(() => adapter.close());
    await expect.poll(() => built.options.length).toBeGreaterThan(0);
    const given = built.options.map((options) => options.createdByRun);
    expect(given.every((call) => call === createdByRun)).toBe(true);
  });
});
