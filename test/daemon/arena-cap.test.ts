import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { daemonCommand } from "../../src/cli/daemon.js";
import { storeProcessCommand } from "../../src/cli/store-process.js";
import { ensureDaemonProcess } from "../../src/core/daemon/ensure.js";
import { dropArenaCap, withArenaCap } from "../../src/core/env/arena-cap.js";
import { coreEnvironmentInputs } from "../../src/core/keys/environment.js";
import { spawnStoreProcess } from "../../src/core/store-process/spawn.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { fakeRepo } from "../status/helpers.js";
import { tempDir } from "../store/helpers.js";
import { CAPPED, NO_USER_ARENAS, recorder, setVars } from "./arena-cap-helpers.js";

/*
 * Spec 025 D26 (row 025-63): on Linux the daemon and the code store process
 * are spawned with glibc's arena cap, `MALLOC_ARENA_MAX=2` marked by
 * `SQUEAL_ARENA_CAP=1`, unless the user set their own arena count; each
 * takes both out of its environment first thing, so nothing it starts
 * inherits them. A user's own value stays everywhere.
 */

const LINUX = process.platform === "linux";
const io = { stdout: () => {}, stderr: () => {} };

let restore: (() => void) | null = null;
afterEach(() => {
  restore?.();
  restore = null;
});

describe("withArenaCap and dropArenaCap", () => {
  const env = { PATH: "/bin" };

  it("adds the cap and its mark on Linux to a copy, leaving the caller's as it was", () => {
    const given = { ...env };
    expect(withArenaCap(given, "linux")).toEqual({
      PATH: "/bin",
      MALLOC_ARENA_MAX: "2",
      SQUEAL_ARENA_CAP: "1",
    });
    expect(given).toEqual(env);
  });

  it.each([
    ["macOS", "darwin", env],
    ["Windows", "win32", env],
    ["FreeBSD", "freebsd", env],
    ["a user's MALLOC_ARENA_MAX", "linux", { ...env, MALLOC_ARENA_MAX: "8" }],
    ["a user's empty MALLOC_ARENA_MAX", "linux", { ...env, MALLOC_ARENA_MAX: "" }],
    [
      "a user's arena_max tunable",
      "linux",
      { ...env, GLIBC_TUNABLES: "glibc.malloc.tcache_count=0:glibc.malloc.arena_max=4" },
    ],
  ] as const)("adds nothing for %s", (_, platform, given) => {
    expect(withArenaCap(given, platform)).toBe(given);
  });

  it("drops a marked cap in place", () => {
    const capped: NodeJS.ProcessEnv = { ...env, MALLOC_ARENA_MAX: "2", SQUEAL_ARENA_CAP: "1" };
    dropArenaCap(capped);
    expect(capped).toEqual(env);
  });

  it.each([
    ["a user's MALLOC_ARENA_MAX", { ...env, MALLOC_ARENA_MAX: "8" }],
    ["a mark other than 1", { ...env, MALLOC_ARENA_MAX: "2", SQUEAL_ARENA_CAP: "0" }],
    ["no cap", env],
  ])("keeps %s", (_, given) => {
    const kept: NodeJS.ProcessEnv = { ...given };
    dropArenaCap(kept);
    expect(kept).toEqual(given);
  });
});

describe("the key's environment input", () => {
  it.each([
    ["no arena count of the user's", { PATH: "/bin" }],
    ["a user's MALLOC_ARENA_MAX=8", { PATH: "/bin", MALLOC_ARENA_MAX: "8" }],
  ])("is the caller's in a daemon started with %s, even allow-listing the cap", (_, caller) => {
    const daemon: NodeJS.ProcessEnv = { ...withArenaCap(caller, "linux") };
    dropArenaCap(daemon);
    const inputs = (env: NodeJS.ProcessEnv) =>
      coreEnvironmentInputs({
        squealVersion: "0.0.0",
        installedDependencies: "deps",
        allowlist: ["MALLOC_ARENA_MAX", "PATH", "SQUEAL_ARENA_CAP"],
        env,
      });
    expect(inputs(daemon)).toEqual(inputs(caller));
  });
});

describe.runIf(LINUX)("the daemon's spawn (ensureDaemonProcess)", () => {
  /** What the daemon `ensureDaemonProcess` spawned from this `process.env` held. */
  async function spawned(vars: Readonly<Record<string, string | undefined>>) {
    restore = setVars(vars);
    const record = recorder(tempDir("squeal-arena-daemon-"));
    const root = fakeRepo().main as AbsolutePath;
    const daemon = await ensureDaemonProcess(root, {
      cli: record.script as AbsolutePath,
      env: {},
      awaitLockMs: 1,
    });
    expect(daemon.result).toBe("spawned");
    return await record.read();
  }

  it("starts the daemon capped when the caller set no arena count", async () => {
    expect(await spawned(NO_USER_ARENAS)).toEqual({ arena: "2", mark: "1", started: "2" });
    expect(process.env.MALLOC_ARENA_MAX).toBeUndefined();
  });

  it("leaves a user's MALLOC_ARENA_MAX=8 as it is, unmarked", async () => {
    const seen = await spawned({ ...NO_USER_ARENAS, MALLOC_ARENA_MAX: "8" });
    expect(seen).toEqual({ arena: "8", mark: null, started: "8" });
  });

  it("adds nothing beside a user's arena_max tunable", async () => {
    const seen = await spawned({ ...NO_USER_ARENAS, GLIBC_TUNABLES: "glibc.malloc.arena_max=4" });
    expect(seen).toEqual({ arena: null, mark: null, started: null });
  });
});

describe.runIf(LINUX)("the code store process's spawn (spawnStoreProcess)", () => {
  async function spawned(env: NodeJS.ProcessEnv) {
    const record = recorder(tempDir("squeal-arena-store-"));
    const launch = { execPath: process.execPath, execArgv: [], cli: record.script };
    const commonDir = join(tempDir("squeal-arena-store-common-"), ".git") as AbsolutePath;
    expect(spawnStoreProcess(commonDir, launch, env)).not.toBeNull();
    return await record.read();
  }

  it("starts it capped from a daemon's environment without the cap", async () => {
    expect(await spawned({ PATH: process.env.PATH })).toEqual({
      arena: "2",
      mark: "1",
      started: "2",
    });
  });

  it("leaves a user's MALLOC_ARENA_MAX=8 as it is, unmarked", async () => {
    expect(await spawned({ PATH: process.env.PATH, MALLOC_ARENA_MAX: "8" })).toEqual({
      arena: "8",
      mark: null,
      started: "8",
    });
  });
});

describe("the daemon's and the store process's start", () => {
  it.each([
    ["squeal daemon", daemonCommand],
    ["squeal store-process", storeProcessCommand],
  ])("%s takes the cap out of process.env first thing", async (_, command) => {
    restore = setVars(CAPPED);
    // A usage error: the command returns at its first check, after the cap left.
    expect(await command([], io)).toBe(2);
    expect(process.env.MALLOC_ARENA_MAX).toBeUndefined();
    expect(process.env.SQUEAL_ARENA_CAP).toBeUndefined();
  });

  it.each([
    ["squeal daemon", daemonCommand],
    ["squeal store-process", storeProcessCommand],
  ])("%s keeps a user's MALLOC_ARENA_MAX=8 for what it starts", async (_, command) => {
    restore = setVars({ ...NO_USER_ARENAS, MALLOC_ARENA_MAX: "8" });
    expect(await command([], io)).toBe(2);
    expect(process.env.MALLOC_ARENA_MAX).toBe("8");
  });
});
