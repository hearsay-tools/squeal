import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { expect } from "vitest";
import {
  machinesPath,
  recordMachine,
} from "../../../src/core/runner-host/remote/machines-store.js";
import { STATIC_CAPABILITIES } from "../../../src/core/runner-host/remote/provider.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import { fakeRepo } from "../../status/helpers.js";
import { NOW } from "../../status/slow-tier-seed.js";
import type { CliCase, CliFixture } from "./cases.js";

/** A local pool and one always-on machine whose worktree is gone. No hooks or live leases. */
function registry(command: "list" | "prune" | "sleep"): CliFixture {
  const { main: cwd } = fakeRepo();
  const env = {
    HOME: cwd,
    XDG_CONFIG_HOME: join(cwd, "config"),
    XDG_STATE_HOME: join(cwd, "state"),
    XDG_CACHE_HOME: join(cwd, "cache"),
    XDG_RUNTIME_DIR: cwd,
  };
  const config = remoteSettingsPath(env);
  mkdirSync(dirname(config), { recursive: true });
  writeFileSync(config, JSON.stringify({ pools: { local: { provider: "local", maxLeases: 2 } } }));
  recordMachine(
    {
      provider: "ssh",
      id: "static:one",
      worktreeId: "removed",
      worktreeRoot: join(cwd, "removed"),
      repositoryKey: cwd,
      destination: "unused.invalid",
      sshArgs: [],
      places: { node: "node", cache: ".cache" },
      capabilities: STATIC_CAPABILITIES,
      status: "awake",
      createdAt: NOW - 1_000,
      lastUsedAt: NOW,
    },
    env,
  );
  const path = machinesPath(env);
  const before = readFileSync(path);
  return {
    cwd,
    env,
    verify(_, result) {
      expect(result.code, result.stderr.toString()).toBe(command === "sleep" ? 1 : 0);
      if (command === "list") {
        expect(JSON.parse(result.stdout.toString())).toMatchObject({
          pools: { local: { maxLeases: 2 } },
          machines: [{ id: "static:one", worktreeExists: false }],
        });
      }
      if (command === "prune")
        expect(result.stdout.toString()).toContain("would release static:one");
      expect(readFileSync(path)).toEqual(before);
    },
  };
}

export const POOL_CASES: readonly CliCase[] = ["pools", "remote"].flatMap((name) => [
  {
    id: `${name}-list-json`,
    argv: [name, "list", "--json"],
    nowMs: NOW,
    recipe: () => registry("list"),
    compareStderr: true,
  },
  {
    id: `${name}-prune-dry-run`,
    argv: [name, "prune", "--dry-run"],
    nowMs: NOW,
    recipe: () => registry("prune"),
    compareStderr: true,
  },
  {
    // The cwd is not the tracked (removed) worktree. Refuse before contacting a daemon or host.
    id: `${name}-sleep-untracked`,
    argv: [name, "sleep"],
    nowMs: NOW,
    recipe: () => registry("sleep"),
    compareStderr: true,
  },
]);
