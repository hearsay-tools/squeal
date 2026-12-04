import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN_DIR, ANTIGRAVITY_SKILL } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR, CODEX_SKILL } from "../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR, PI_SKILL } from "../../src/harness/pi/build.js";

/*
 * Row 026-57 (spec 026 Part 4, D18 to D23): the skill's policy reference says how to
 * configure pools in `pools.json` and what a stack does, so an agent or a user can
 * predict where a worktree's tests run. The four copies of the reference are one text.
 * Row 026-104 (spec 026 D30): the file is `pools.json` with `remote.json` read as its
 * fallback, the command is `squeal pools`, and `remote.allowed: false` keeps `local`.
 */

const POLICY = "references/policy.md";
const policy = readFileSync(join(PLUGIN_DIR, "skills/squeal", POLICY), "utf8");
const remote = policy.slice(
  policy.indexOf("## Pools and remote runs"),
  policy.indexOf("### Pools"),
);
const pools = policy.slice(policy.indexOf("### Pools"), policy.indexOf("## Complexity"));
const allowedRow = policy.split("\n").find((line) => line.startsWith("| `remote.allowed` |")) ?? "";

describe("the policy reference on pools (026-57)", () => {
  it("has a pools part inside the remote runs section, with an example of a stack", () => {
    expect(policy).not.toContain("## Remote runs");
    expect(policy.indexOf("## Pools and remote runs")).toBeGreaterThan(-1);
    expect(policy.indexOf("## Pools and remote runs")).toBeLessThan(policy.indexOf("### Pools"));
    expect(pools).toContain('"pools": {');
    expect(pools).toContain('"stack": ["local", "lan-1", "cloud"]');
    expect(pools).toContain('"maxLeases": 2');
  });

  it("names every key of a pool and of a stacked entry, with its default", () => {
    for (const row of [
      '| `provider` | `"ssh"` |',
      "| `maxLeases` | no cap |",
      "| `stack` | required |",
      "| `start` |",
      '| `whenFull` | `"wait"` |',
    ]) {
      expect(pools).toContain(row);
    }
    for (const value of ['`"wait"`', '`"local"`', '`"not-run"`']) {
      expect(pools).toContain(value);
    }
  });

  it("says when a lease is taken, which pool is used, how long it is held and what never spills", () => {
    expect(pools).toContain("a session that owes no test work holds no lease");
    expect(pools).toContain('under `"eager"` the daemon takes one at its start');
    expect(pools).toContain("the first pool with a free lease");
    expect(pools).toContain("held until the daemon exits");
    expect(pools).toContain("30 minutes after its last use by default");
    expect(pools).toContain("A failing `remote.setup` does not spill");
    expect(pools).toContain("An older Squeal ignores a stacked entry and runs here");
  });

  it("names pools.json, with remote.json read only when pools.json is absent (D30.1)", () => {
    expect(remote).toContain("`~/.config/squeal/pools.json` (under `$XDG_CONFIG_HOME` when set)");
    expect(remote).toContain(
      "When `pools.json` does not exist, Squeal reads `~/.config/squeal/remote.json`",
    );
    expect(remote).toContain("When both exist, Squeal reads only `pools.json`");
    expect(remote).toContain("Squeal never falls back to `remote.json` then");
    expect(allowedRow).toContain("`~/.config/squeal/pools.json` (or the older `remote.json`)");
    expect(policy).not.toContain("secret goes into `remote.json`");
  });

  it("names squeal pools for list, sleep and prune, and squeal remote only as its alias (D30.2)", () => {
    for (const command of ["list", "sleep", "prune"]) {
      expect(policy).toContain(`\`squeal pools ${command}\``);
      expect(policy).not.toContain(`\`squeal remote ${command}\``);
    }
    expect(pools).toContain("`squeal remote` still works as a deprecated alias of `squeal pools`");
  });

  it("says remote.allowed: false forbids remote pools but keeps local's maxLeases and whenFull (D30.3)", () => {
    expect(allowedRow).toContain("`false` forbids remote pools and remote lanes");
    expect(allowedRow).toContain("`local`'s `maxLeases` and `whenFull` still apply");
    expect(pools).toContain(
      "a stack that includes a `local` pool passes every other pool as forbidden and runs through `local`",
    );
    expect(pools).toContain(
      "a stack with no `local` pool, runs here, takes no lease and has no cap",
    );
    expect(pools).not.toContain("is held back by neither `local`'s `maxLeases` nor `whenFull`");
  });

  it("is one text in the Claude Code, Antigravity, Codex and Pi copies", () => {
    for (const dir of [
      join(ANTIGRAVITY_PLUGIN_DIR, ANTIGRAVITY_SKILL),
      join(CODEX_RUNTIME_DIR, CODEX_SKILL),
      join(PI_PLUGIN_DIR, PI_SKILL),
    ]) {
      expect(readFileSync(join(dir, POLICY), "utf8")).toBe(policy);
    }
  });
});
