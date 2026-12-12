import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN_DIR } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR, CODEX_SKILL } from "../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR, PI_SKILL } from "../../src/harness/pi/build.js";

/*
 * Row 005-163 (005 D6 as amended 2026-12-13): the runtime skill promises no
 * run after every edit, and sends a capability question to the installed
 * Squeal (its version, the policy reference, command help, the effective
 * checks and setup's `config.problems`) before a feature is ruled out. The
 * online cookbook is optional examples, never required. Every installed
 * runtime copy says it; the fixed Codex plugin is left alone.
 */

const COPIES = {
  "claude-code": join(PLUGIN_DIR, "skills/squeal"),
  "codex-runtime": join(CODEX_RUNTIME_DIR, CODEX_SKILL),
  pi: join(PI_PLUGIN_DIR, PI_SKILL),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, "skills/squeal"),
};
const SETUPS = {
  "claude-code": join(PLUGIN_DIR, "skills/setup"),
  "codex-runtime": join(CODEX_RUNTIME_DIR, "skills/setup"),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, "skills/setup"),
};
const COOKBOOK = "https://squeal.hearsay.tools/cookbook.md";
const read = (dir: string) => readFileSync(join(dir, "SKILL.md"), "utf8");
const steps = (text: string) =>
  text.slice(text.indexOf("1. **"), text.indexOf("## Reading a header"));
const intro = (text: string) => text.slice(text.indexOf("# Squeal"), text.indexOf("## Steps"));
/** The intro's paragraph that says what Squeal runs, after any harness paragraph. */
const promise = (text: string) =>
  intro(text)
    .split("\n\n")
    .find((p) => p.startsWith("Squeal runs this repository's")) ?? "";
const step1 = (text: string) => text.slice(text.indexOf("1. **"), text.indexOf("2. **"));

describe.each(Object.entries(COPIES))("the %s runtime skill (005-163)", (_name, dir) => {
  const body = read(dir);

  it("promises no run after every edit: each check runs at its moment", () => {
    expect(body).not.toContain("after every edit");
    expect(promise(body)).toContain("each at the moment `squeal checks` shows");
    expect(promise(body)).toContain("or only when you ask");
  });

  it("checks the installed Squeal before it rules a capability out", () => {
    const step = step1(body);
    expect(step).toContain("Before you say Squeal cannot do something");
    for (const source of [
      "`squeal --version`",
      "`references/policy.md`",
      "`squeal <command> --help`",
      "`squeal checks`",
    ]) {
      expect(step).toContain(source);
    }
  });

  it("reads `config.problems` for a missing group and tells rejected, off and manual from unsupported", () => {
    const step = step1(body);
    expect(step).toContain("`config.problems` in `squeal setup --check --json`");
    expect(step).toContain("rejected");
    expect(step).toContain('`"manual"`');
    expect(step).toContain("turned off");
    expect(step).toContain("not a missing feature");
  });

  it("points at the cookbook for optional examples, never as a requirement", () => {
    const step = step1(body);
    expect(step).toContain(COOKBOOK);
    expect(step).toMatch(/optional/i);
    expect(step).not.toMatch(/(must|first) (read|fetch|open)[^.]*cookbook/i);
  });

  it("says the same steps as the Claude Code copy", () => {
    expect(steps(body)).toBe(steps(read(COPIES["claude-code"])));
    expect(promise(body)).toBe(promise(read(COPIES["claude-code"])));
  });
});

describe.each(Object.entries(SETUPS))("the %s setup skill (005-163)", (_name, dir) => {
  const body = read(dir);

  it("checks installed help before calling a suite unsupported, with the cookbook optional", () => {
    expect(body).toContain("`squeal <command> --help`");
    expect(body).toContain(COOKBOOK);
    expect(body).toMatch(/optional/i);
  });

  it("reads each `config.problems` entry as one Squeal left out, with its reason", () => {
    expect(body).toContain("each `config.problems` entry names one Squeal left out and why");
  });
});
