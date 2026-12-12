import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { DEFAULT_BACKGROUND_SHARE } from "../../src/core/capacity/background.js";
import { loadUserConfig, userConfigPath } from "../../src/core/daemon/user-config.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";

/*
 * Row 005-163 (the human, 2026-12-13): an agent that cannot fetch the
 * cookbook answers capacity questions from the local policy reference, so
 * its host table names every key of the user config `user-config.ts`
 * reads, with the defaults and scopes it applies.
 */

const policy = readFileSync(join(PLUGIN_DIR, "skills/squeal/references/policy.md"), "utf8");
const host = policy.slice(
  policy.indexOf("## Host config"),
  policy.indexOf("## Pools and remote runs"),
);
const row = (key: string) =>
  host.split("\n").find((line) => line.startsWith(`| \`${key}\` |`)) ?? "";

describe("the policy reference's host config (005-163)", () => {
  it("has a row for every key the user config reads", () => {
    const { config } = loadUserConfig({ env: { HOME: "/nonexistent-005-163" }, cpus: 8 });
    const keys = [
      ...Object.keys(config.capacity).map((k) => `capacity.${k}`),
      ...Object.keys(config.runner).map((k) => `runner.${k}`),
    ];
    expect(keys.sort()).toEqual([
      "capacity.backgroundShare",
      "capacity.groupSlotScope",
      "capacity.hostSlots",
      "capacity.projects",
      "runner.hostIdleMinutes",
    ]);
    for (const key of keys) expect(row(key), key).not.toBe("");
  });

  it("gives the defaults the loader applies", () => {
    const { config } = loadUserConfig({ env: { HOME: "/nonexistent-005-163" }, cpus: 8 });
    expect(config.capacity.hostSlots).toBe(7);
    expect(row("capacity.hostSlots")).toContain("the CPU count minus one, at least 1");
    expect(row("capacity.hostSlots")).toContain("cut to the CPU count");
    expect(row("capacity.backgroundShare")).toContain(`\`${DEFAULT_BACKGROUND_SHARE}\``);
    expect(row("capacity.projects")).toContain("`{}`");
    expect(row("capacity.projects")).toContain("absolute path");
    expect(row("capacity.projects")).toContain('`{ "slots": n }`');
  });

  it("keeps each key's scope: per user and machine, edit tiers outside the pool", () => {
    expect(host).toContain("per user and never committed");
    expect(row("capacity.hostSlots")).toContain("every daemon of this user");
    expect(row("capacity.hostSlots")).toContain("An edit's tests run without a slot");
    expect(row("capacity.projects")).toContain("every worktree of that repository together");
    expect(row("capacity.backgroundShare")).toContain(
      "edit tiers, named waits, checkpoints and your own runs",
    );
    expect(host).toContain("applies to daemons started after the edit");
  });

  it("uses $XDG_CONFIG_HOME only when it is absolute, as the loader does", () => {
    expect(userConfigPath({ XDG_CONFIG_HOME: "rel", HOME: "/h" })).toBe(
      "/h/.config/squeal/config.json",
    );
    expect(userConfigPath({ XDG_CONFIG_HOME: "/x", HOME: "/h" })).toBe("/x/squeal/config.json");
    expect(host).toContain("under `$XDG_CONFIG_HOME` when it is an absolute path");
  });

  it("is the same in every runtime copy", () => {
    for (const dir of ["antigravity", "codex-runtime", "pi"]) {
      const copy = readFileSync(
        join(PLUGIN_DIR, "..", dir, "skills/squeal/references/policy.md"),
        "utf8",
      );
      expect(copy).toBe(policy);
    }
  });
});
