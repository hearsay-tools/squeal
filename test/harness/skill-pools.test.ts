import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN_DIR, ANTIGRAVITY_SKILL } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR, CODEX_SKILL } from "../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR, PI_SKILL } from "../../src/harness/pi/build.js";

/*
 * Row 026-57 (spec 026 Part 4, D18 to D23): the skill's policy reference says how to
 * configure pools in `remote.json` and what a stack does, so an agent or a user can
 * predict where a worktree's tests run. The four copies of the reference are one text.
 */

const POLICY = "references/policy.md";
const policy = readFileSync(join(PLUGIN_DIR, "skills/squeal", POLICY), "utf8");
const pools = policy.slice(policy.indexOf("### Pools"), policy.indexOf("## Complexity"));

describe("the policy reference on pools (026-57)", () => {
  it("has a pools part inside the remote runs section, with an example of a stack", () => {
    expect(policy.indexOf("## Remote runs")).toBeLessThan(policy.indexOf("### Pools"));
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
    expect(pools).toContain("under `\"eager\"` the daemon takes one at its start");
    expect(pools).toContain("the first pool with a free lease");
    expect(pools).toContain("held until the daemon exits");
    expect(pools).toContain("30 minutes after its last use by default");
    expect(pools).toContain("A failing `remote.setup` does not spill");
    expect(pools).toContain("An older Squeal ignores a stacked entry and runs here");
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
