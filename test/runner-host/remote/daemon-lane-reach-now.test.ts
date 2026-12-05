import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import type { RemoteLaneRunner } from "../../../src/core/runner-host/remote/lane.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { POLICY, REPORT } from "../fake-channel.js";
import { until } from "./lane-fixture.js";
import { fake, servedHosts, VERSION } from "./share-fixture.js";

/*
 * Row 026-108 S1 (#343): the daemon's remote, over a `command` machine,
 * reaches each of its lanes down after a loss at once on `reachNow`, past
 * the backoff (30 s at the first failure), and leaves a ready one alone.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-daemon-reach-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

describe("the daemon's remote on an explicit request (row 026-108 S1)", () => {
  it("connects a lane that lost its host again at once, past the backoff", async () => {
    const dir = mkdtempSync(join(scratch, "p-"));
    const root = join(dir, "repo");
    const remoteRoot = join(dir, "remote", "root");
    for (const sub of ["src", "test"]) mkdirSync(join(root, sub), { recursive: true });
    mkdirSync(remoteRoot, { recursive: true });
    mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
    writeFileSync(join(root, "src/a.ts"), "export const a = 1;\n");
    writeFileSync(join(root, "test/a.test.ts"), "import '../src/a';\n");
    execFileSync("git", ["init", "-q", root]);
    const real = realpathSync(root);
    const hook = (name: string, body = "") => {
      const path = join(dir, `${name}.mjs`);
      writeFileSync(path, body);
      return [process.execPath, path];
    };
    const answer = { v: 1, id: "lan", destination: "dev@lan-box", sleepOnIdle: true };
    const env = {
      XDG_CONFIG_HOME: join(dir, "xdg"),
      XDG_STATE_HOME: join(dir, "state"),
      HOME: join(dir, "home"),
      PATH: process.env.PATH,
    };
    writeFileSync(
      remoteSettingsPath(env),
      JSON.stringify({
        repositories: {
          [real]: {
            provider: "command",
            providerConfig: {
              acquire: hook("acquire", `console.log(${JSON.stringify(JSON.stringify(answer))});`),
              wake: hook("wake"),
              sleep: hook("sleep"),
              release: hook("release"),
            },
            whenLost: "not-run",
          },
        },
      }),
    );
    let ended = true;
    let starts = 0;
    const served = servedHosts(real, remoteRoot, () => async (files) => ({
      ...REPORT,
      completedFiles: [...files],
    }));
    const remote = createDaemonRemote({
      root: real,
      commonDir: join(real, ".git"),
      version: VERSION,
      launch: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
      policy: () => DEFAULT_POLICY,
      note: () => {},
      lastNote: () => undefined,
      log: () => {},
      env,
      startHost: async (options) => {
        starts++;
        if (ended) throw new Error("the host ended");
        return served(options);
      },
    });
    if (remote === null) throw new Error("no remote");
    const lane = remote.wrap({
      runner: "vitest",
      local: fake("vitest", async () => REPORT),
      start: { options: { childEnv: {} }, policy: () => POLICY },
    }) as unknown as RemoteLaneRunner;
    onTestFinished(async () => {
      await lane.close();
      await remote.release();
    });

    await until(() => lane.report().state === "unreachable");
    expect(starts).toBe(1);
    ended = false;
    remote.reachNow?.();
    await until(() => lane.report().state === "ready");
    expect(starts).toBe(2);
    // Ready: a second request connects nothing more.
    remote.reachNow?.();
    expect(starts).toBe(2);
    expect(lane.report().state).toBe("ready");
  });
});
