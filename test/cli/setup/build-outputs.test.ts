import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { buildOutputCandidates } from "../../../src/cli/setup/build-outputs.js";
import { buildPlan } from "../../../src/cli/setup/plan.js";
import { readRepoFacts } from "../../../src/cli/setup/repo.js";
import { cezarionShaped, cleanupFixtures, harnessEnv, json, squealShaped } from "./fixture.js";

/*
 * Spec 005 D3 "Slow tests and build-output tests" step 2, the evidence row
 * 005-70's exclude candidates come from: on the fixtures of
 * `research/wave-0-checks.md` 7's two repositories, each slow group's
 * candidates with their evidence, as row 005-12 found them, and since 005-70
 * a tracked directory a gitignore rule names (`plugins/codex/dist`).
 */

afterEach(cleanupFixtures);

/** The candidates of the first slow group setup finds at `root`. */
async function candidates(root: string) {
  const [group] = (await buildPlan(root, { env: harnessEnv() })).slow.groups;
  if (group === undefined) throw new Error("no slow group");
  return buildOutputCandidates(await readRepoFacts(root), group.dir, group.files);
}

describe("build-output candidates", () => {
  it("this repository's shape: dist and plugins as siblings, only plugins and its committed bundle named", async () => {
    expect(await candidates(squealShaped())).toEqual([
      {
        path: "dist",
        exists: false,
        ignored: true,
        evidence: [
          { rule: "bin", detail: './package.json bin "dist/cli/index.js"', weak: false },
          { rule: "files", detail: './package.json files "dist"', weak: true },
          {
            rule: "build-script",
            detail: "build script .:build (tsc -p tsconfig.build.json) writes dist",
            weak: false,
          },
        ],
        namedBy: [],
      },
      {
        path: "plugins",
        exists: true,
        ignored: false,
        evidence: [
          { rule: "files", detail: './package.json files "plugins"', weak: true },
          {
            rule: "named",
            detail: 'named by 1 of 2 test files, such as "plugins/codex/dist/cli/squeal.mjs"',
            weak: false,
          },
        ],
        namedBy: ["test/e2e/plugin-copy.test.ts"],
      },
      {
        path: "plugins/codex/dist",
        exists: true,
        ignored: true,
        evidence: [
          {
            rule: "named",
            detail:
              'gitignored, named by 1 of 2 test files, such as "plugins/codex/dist/cli/squeal.mjs"',
            weak: false,
          },
        ],
        namedBy: ["test/e2e/plugin-copy.test.ts"],
      },
    ]);
  });

  it("an explicit relative import of root dist names dist past plugins' suffix (005-42 B2)", async () => {
    const root = squealShaped({
      "squeal.config.json": json({}),
      "test/e2e/plugin-copy.test.ts": `await import("../../dist/cli/squeal.mjs");\nconst bundled = "plugins/codex/dist/cli/squeal.mjs";\n`,
      // The bare string stays ambiguous: it ends plugins' tracked bundle too.
      "test/e2e/shipped-plugin.test.ts": `const bundle = "dist/cli/squeal.mjs";\n`,
    });
    mkdirSync(join(root, "dist/cli"), { recursive: true });
    writeFileSync(join(root, "dist/cli/squeal.mjs"), "\n");
    const found = await candidates(root);
    expect(found.map((a) => [a.path, a.evidence.map((e) => e.rule)])).toEqual([
      ["dist", ["bin", "files", "build-script", "named"]],
      ["plugins", ["files", "named"]],
      ["plugins/codex/dist", ["named"]],
    ]);
    expect(found[0]?.evidence.at(-1)?.detail).toBe(
      'gitignored, named by 1 of 2 test files, such as "../../dist/cli/squeal.mjs"',
    );
  });

  // Spec 010 D13: a tsrs build reads its output directory from the tsconfig, as tsc does.
  it("a tsrs build script names its tsconfig's outDir when no manifest field does", async () => {
    const root = squealShaped({
      "package.json": json({
        name: "squeal",
        scripts: {
          build: "tsrs --fast -p tsconfig.build.json && npm run build:plugin",
          test: "vitest run",
        },
        devDependencies: { vitest: "^3.0.0" },
      }),
    });
    const found = await candidates(root);
    expect(found.find((a) => a.path === "dist")).toEqual({
      path: "dist",
      exists: false,
      ignored: true,
      evidence: [
        {
          rule: "build-script",
          detail: "build script .:build (tsrs --fast -p tsconfig.build.json) writes dist",
          weak: false,
        },
      ],
      namedBy: [],
    });
  });

  it("cezarion's shape: three candidates, a string naming one only as a path under it", async () => {
    const found = await candidates(cezarionShaped());
    expect(found.map((a) => [a.path, a.exists, a.ignored, a.evidence.map((e) => e.rule)])).toEqual([
      ["packages/cezar/dist", true, true, ["bin", "exports", "files", "build-script", "named"]],
      ["packages/cezar/scripts", true, false, ["files"]],
      ["packages/cezar/web/dist", false, true, ["files", "named"]],
    ]);
    const named = (path: string) =>
      found.find((a) => a.path === path)?.evidence.find((e) => e.rule === "named")?.detail;
    expect(named("packages/cezar/dist")).toBe(
      'gitignored, named by 1 of 2 test files, such as "../../dist/application-update/service.js"',
    );
    expect(named("packages/cezar/web/dist")).toBe(
      'gitignored, named by 1 of 2 test files, such as "web/dist/index.html"',
    );
  });

  // 005 D3 as amended 2026-12-04: a path in a comment names nothing.
  it("takes no path from a JSDoc backtick or a line comment", async () => {
    const root = squealShaped({
      "test/e2e/plugin-copy.test.ts":
        '/**\n * Runs against `dist/` and `plugins/codex/dist/` once built.\n */\n// see "dist/cli/squeal.mjs"\nconst a = "src/cli/index.ts"; // "plugins/codex/dist/x"\n',
      "test/e2e/shipped-plugin.test.ts": 'const url = "https://example.com/dist/a";\n',
    });
    const found = await candidates(root);
    expect(found.filter((c) => c.namedBy.length > 0)).toEqual([]);
    const [group] = (await buildPlan(root, { env: harnessEnv() })).slow.groups;
    expect(group?.buildOutputs).toEqual([]);
    expect(group?.exclude).toBeNull();
  });

  it("calls a gitignored agent or tool folder the tests name no build output", async () => {
    const root = squealShaped({
      ".gitignore": "node_modules/\ndist/\n.agents/\n.ai/qa/\n",
      "test/e2e/plugin-copy.test.ts": 'const a = ".agents/skills/worker/SKILL.md";\n',
      "test/e2e/shipped-plugin.test.ts": 'const b = ".ai/qa/report.json";\n',
    });
    for (const dir of [".agents/skills/worker", ".ai/qa"])
      mkdirSync(join(root, dir), { recursive: true });
    writeFileSync(join(root, ".agents/skills/worker/SKILL.md"), "\n");
    writeFileSync(join(root, ".ai/qa/report.json"), "{}\n");
    const found = await candidates(root);
    // Each is a named, gitignored candidate, with no build evidence.
    const named = (path: string) => found.find((c) => c.path === path);
    for (const path of [".agents", ".ai/qa"]) {
      expect(named(path)).toMatchObject({ ignored: true, evidence: [{ rule: "named" }] });
    }
    const [group] = (await buildPlan(root, { env: harnessEnv() })).slow.groups;
    expect(group?.buildOutputs).toEqual([]);
    expect(group?.exclude).toBeNull();
  });
});
