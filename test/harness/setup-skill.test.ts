import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { SETUP_USAGE } from "../../src/cli/setup/command.js";
import { ANTIGRAVITY_PLUGIN_DIR } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR } from "../../src/harness/codex/build.js";

/*
 * Spec 005 D3 "The skill", as amended 2026-12-04 (row 005-148):
 * `/squeal:setup` and `$squeal:setup` author the setup. The skill reads
 * `squeal setup --plan --json`, the policy reference and the repository, asks
 * the user the judgment calls, wires the harnesses through `squeal setup`,
 * writes a minimal `squeal.config.json` itself and verifies it with
 * `squeal setup --check` and `squeal checks`. One text serves every harness:
 * the Codex runtime's and the Antigravity plugin's builds copy it unchanged.
 */

const SKILL = join(PLUGIN_DIR, "skills/setup");
const COPIES = {
  codex: join(CODEX_RUNTIME_DIR, "skills/setup"),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, "skills/setup"),
};
const body = readFileSync(join(SKILL, "SKILL.md"), "utf8");

const files = (dir: string) => readdirSync(dir, { recursive: true, encoding: "utf8" }).sort();

/** Each `--flag` in a code span that runs `squeal setup`. */
function setupFlags(text: string): string[] {
  const spans = [...text.matchAll(/`([^`]*)`/g)].map((m) => m[1] as string);
  const commands = spans.filter((s) => s.startsWith("squeal setup") || s.startsWith("--"));
  return [...new Set(commands.flatMap((s) => [...s.matchAll(/--[a-z][a-z-]*/g)].map((m) => m[0])))];
}

describe("the setup skill", () => {
  it.each(Object.entries(COPIES))("is the same files in the %s plugin", (_, dir) => {
    expect(files(dir)).toEqual(files(SKILL));
    for (const f of files(SKILL)) {
      expect(readFileSync(join(dir, f), "utf8"), f).toBe(readFileSync(join(SKILL, f), "utf8"));
    }
  });

  it("is named setup, so the harnesses list it as squeal:setup", () => {
    expect(body).toMatch(/^---\nname: setup\ndescription: Use when [^\n]+\n---\n/);
    expect(body).toContain("/squeal:setup");
    expect(body).toContain("$squeal:setup");
  });

  it("names only flags `squeal setup` takes", () => {
    const usage = new Set(SETUP_USAGE.match(/--[a-z][a-z-]*/g));
    const named = setupFlags(body);
    expect(named.filter((f) => !usage.has(f))).toEqual([]);
    for (const flag of ["--plan", "--json", "--check", "--yes", "--no-warmup", "--no-trust"]) {
      expect(named).toContain(flag);
    }
  });

  it("finds the CLI in each harness", () => {
    expect(body).toContain(`\`"\${CLAUDE_PLUGIN_ROOT}/bin/squeal"\``);
    expect(body).toContain(
      '`node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`, the plugin root being the directory that holds `skills/setup/`',
    );
    expect(body).toContain("Antigravity: the command the SQUEAL messages name");
  });

  it("inspects the plan, the policy reference and the repository's own configs", () => {
    expect(body).toContain("`squeal setup --plan --json`");
    expect(body).toContain("`../squeal/references/policy.md`");
    for (const source of ["vitest.config.*", "package.json", "CI workflows", "AGENTS.md"]) {
      expect(body).toContain(source);
    }
    expect(body).toContain("test a real build output, or build a temp fixture of its own");
  });

  it("asks the judgment calls through AskUserQuestion, and otherwise writes nothing", () => {
    expect(body).toContain("`AskUserQuestion`");
    expect(body).toContain("at most 4 questions a round");
    expect(body).toMatch(/`claude -p`, `codex exec`/);
    expect(body).toContain("end the turn without writing anything");
    for (const choice of ["`checks`", '`at: "manual"`', "`slow.include`", "`vitest.exclude`"]) {
      expect(body).toContain(choice);
    }
    expect(body).toContain("`vitest.excludeProjects`");
    expect(body).toContain("`oxlint`");
    expect(body).toContain("`eslint`");
  });

  // Rows 005-47, 005-79, 005-80: Squeal lines outside the block, and what the config leaves out.
  it("shows the plan's existing Squeal lines and what it leaves out or runs twice", () => {
    expect(body).toContain("when `squealMentions` names a line, show it");
    expect(body).toContain("Show the plan's `not run:` and `run twice:` lines, each with its fix.");
  });

  it("wires every harness through squeal setup, none included", () => {
    expect(body).toContain(
      "`squeal setup --yes --no-warmup --block none --slow none --harness <chosen>`",
    );
    for (const harness of ["claude-code", "codex", "antigravity", "none"]) {
      expect(body).toContain(`\`--harness ${harness}\``);
    }
  });

  // Row 005-41, from cezar: `.ai/qa/test-env.json` is rewritten on each boot, so never an input.
  it("writes a minimal config, and a bootstrap-rewritten file goes in runtimeFiles", () => {
    expect(body).toContain(
      "only the keys that differ from their defaults, never a dump of defaults",
    );
    expect(body).toContain("never goes in `inputs`");
    expect(body).toContain("`runtimeFiles`");
  });

  it("verifies with squeal setup --check and squeal checks, and never commits", () => {
    expect(body).toContain("Run `squeal setup --check` and `squeal checks`");
    expect(body).toContain("`git diff --stat`");
    expect(body).toContain("Never commit or stage.");
  });

  it("says where a warm-up from the skill runs, and gives the terminal command", () => {
    expect(body).toContain("this session's daemon, which exits 3 s after the last session ends");
    expect(body).toContain("`squeal warmup`");
  });

  it("offers the launcher as install.sh copies it", () => {
    expect(body).toContain("bin/squeal-launcher");
    expect(body).toContain(`\${SQUEAL_BIN_DIR:-$HOME/.local/bin}/squeal`);
    expect(body).toContain("# squeal-launcher format");
  });

  it("stays shorter than the squeal skill's own budget", () => {
    expect(body.length).toBeLessThan(5_000);
  });
});
