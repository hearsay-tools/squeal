import { statSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { machinesPath } from "../../src/core/runner-host/remote/machines-store.js";
import {
  legacyRemoteSettingsPath,
  poolsSettingsPath,
} from "../../src/core/runner-host/remote/settings.js";
import { runShell } from "../e2e/shell.js";
import { runNode } from "./bundle-helpers.js";
import { testRuntimeDir, testUserDirs } from "./user-dirs.js";

/*
 * Review 0.1.658 B5: the helpers that start the shipped CLI with the real
 * HOME give it private config and state directories, so its remote config
 * and machine registry are never the user's. `remote-prune-sentinel.test.ts`
 * proves it with a real daemon; this checks each helper's environment.
 */

const home = process.env.HOME ?? "";
const PRINT =
  "console.log(JSON.stringify({ c: process.env.XDG_CONFIG_HOME, s: process.env.XDG_STATE_HOME }))";

function expectPrivate(out: string): void {
  const { c, s } = JSON.parse(out) as { c: string; s: string };
  expect({ c, s }).toEqual({ c: testUserDirs().XDG_CONFIG_HOME, s: testUserDirs().XDG_STATE_HOME });
  const env = { HOME: home, XDG_CONFIG_HOME: c, XDG_STATE_HOME: s };
  // Spec 026 D30.1: neither pools.json nor its fallback remote.json is the user's.
  expect(poolsSettingsPath(env).startsWith(`${home}/`)).toBe(false);
  expect(legacyRemoteSettingsPath(env).startsWith(`${home}/`)).toBe(false);
  expect(machinesPath(env).startsWith(`${home}/`)).toBe(false);
}

describe("test helpers never hand a CLI the user's remote files (review 0.1.658 B5)", () => {
  it("runNode", async () => {
    expectPrivate((await runNode(["-e", PRINT], "")).stdout);
  });

  it("runShell", async () => {
    const run = await runShell("sh", `"${process.execPath}" -e '${PRINT}'`, "", process.cwd(), {});
    expectPrivate(run.stdout);
  });

  it("an env that names its own directories keeps them", async () => {
    const run = await runNode(["-e", PRINT], "", { XDG_CONFIG_HOME: "/c", XDG_STATE_HOME: "/s" });
    expect(JSON.parse(run.stdout)).toEqual({ c: "/c", s: "/s" });
  });
});

describe("hook bundles a test runs never use the real /tmp/squeal-<uid>", () => {
  const RUNTIME = "console.log(process.env.XDG_RUNTIME_DIR ?? '')";

  it("runNode gives a private XDG_RUNTIME_DIR, mode 0700, unless env names its own", async () => {
    expect((await runNode(["-e", RUNTIME], "")).stdout.trim()).toBe(testRuntimeDir());
    expect(statSync(testRuntimeDir()).mode & 0o777).toBe(0o700);
    const own = await runNode(["-e", RUNTIME], "", { XDG_RUNTIME_DIR: "/r" });
    expect(own.stdout.trim()).toBe("/r");
  });
});
