import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { detectLint } from "../../../src/cli/setup/lint.js";
import { readRepoFacts } from "../../../src/cli/setup/repo.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { initRepo } from "../../hash/git-repo.js";
import { cleanupFixtures, json, scratch } from "./fixture.js";

/* Spec 005 D3 as amended 2026-12-04, row 005-145; spec 017 D1, D11: the linters `setup --plan` reports. */

afterEach(cleanupFixtures);

function repo(files: Readonly<Record<string, string>>): AbsolutePath {
  const root = scratch("squeal-setup-lint-");
  initRepo(root, { ".gitignore": "node_modules\n", ...files });
  return root as AbsolutePath;
}

function install(root: string, tool: string): void {
  mkdirSync(join(root, "node_modules", tool), { recursive: true });
  writeFileSync(
    join(root, "node_modules", tool, "package.json"),
    json({ name: tool, version: "1.0.0" }),
  );
}

async function detect(root: AbsolutePath, policy = DEFAULT_POLICY) {
  return detectLint(root, (await readRepoFacts(root)).tracked, policy);
}

describe("detectLint (row 005-145)", () => {
  it("reports an installed ESLint with its flat and legacy configs, and oxlint absent", async () => {
    const root = repo({
      "eslint.config.mjs": "export default [];\n",
      "packages/a/.eslintrc.json": "{}\n",
      "packages/a/eslint.config.ts.bak": "\n",
      "src/eslint.ts": "\n",
    });
    install(root, "eslint");
    expect(await detect(root)).toEqual({
      enabled: false,
      configuredTools: ["eslint", "oxlint"],
      detected: [
        {
          tool: "eslint",
          installed: true,
          configFiles: ["eslint.config.mjs", "packages/a/.eslintrc.json"],
        },
        { tool: "oxlint", installed: false, configFiles: [] },
      ],
    });
  });

  it("reports oxlint installed above the root with its config files", async () => {
    const parent = scratch("squeal-setup-lint-parent-");
    install(parent, "oxlint");
    const root = join(parent, "app") as AbsolutePath;
    initRepo(root, { ".oxlintrc.json": "{}\n", "tools/oxlint.config.ts": "\n", ".eslintrc": "\n" });
    const fact = await detect(root, {
      ...DEFAULT_POLICY,
      lint: { ...DEFAULT_POLICY.lint, enabled: true, tools: ["oxlint"] },
    });
    expect(fact.enabled).toBe(true);
    expect(fact.configuredTools).toEqual(["oxlint"]);
    expect(fact.detected).toEqual([
      { tool: "eslint", installed: false, configFiles: [".eslintrc"] },
      {
        tool: "oxlint",
        installed: true,
        configFiles: [".oxlintrc.json", "tools/oxlint.config.ts"],
      },
    ]);
  });

  it("reads no config file inside node_modules, fixtures or docs", async () => {
    const root = repo({
      "vendor/node_modules/x/eslint.config.js": "\n",
      "test/fixtures/lint/eslint.config.mjs": "\n",
      "docs/probes/fixture/.oxlintrc.json": "{}\n",
    });
    const fact = await detect(root);
    expect(fact.detected.every((d) => d.configFiles.length === 0 && !d.installed)).toBe(true);
  });
});
