import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN_DIR } from "../../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR } from "../../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR } from "../../../src/harness/pi/build.js";

/* Spec 007 D8: both plugins' squeal skills name pytest projects where they name node:test. */

const read = (dir: string, file: string) => readFileSync(join(dir, "skills/squeal", file), "utf8");

describe("the squeal skill names pytest (spec 007 D8)", () => {
  it.each([PLUGIN_DIR, CODEX_RUNTIME_DIR])("in %s", (dir) => {
    expect(read(dir, "SKILL.md")).toContain(
      "the node:test tests of the `nodeTest` projects, the pytest tests of the `pytest` projects,",
    );
    expect(read(dir, "references/reports.md")).toContain("`nodeTest[].slow`, `pytest[].slow`");
    expect(read(dir, "references/commands.md")).toContain(
      "a pytest project's config or a sync of its environment every file of that project",
    );
  });

  /* Row 005-159: the 0.1.749 setup audit found Jest projects missing from the coverage list. */
  it.each([PLUGIN_DIR, CODEX_RUNTIME_DIR, ANTIGRAVITY_PLUGIN_DIR, PI_PLUGIN_DIR])(
    "names Jest projects in %s",
    (dir) => {
      expect(read(dir, "SKILL.md")).toContain(
        "the pytest tests of the `pytest` projects, the Jest tests of the `jest` projects, and the slow test files",
      );
      const reports = read(dir, "references/reports.md");
      expect(reports).toContain("(Vitest, node:test, pytest or Jest, each named)");
      expect(reports).toContain("`nodeTest[].slow`, `pytest[].slow`, `jest[].slow`");
    },
  );

  it("is the same text in both plugins but for Codex's paragraph on the CLI", () => {
    const codex = read(CODEX_RUNTIME_DIR, "SKILL.md").replace(/\nUnder Codex `squeal`[^\n]*\n/, "");
    expect(codex).toBe(read(PLUGIN_DIR, "SKILL.md"));
  });
});
