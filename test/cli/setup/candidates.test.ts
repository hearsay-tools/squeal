import { symlinkSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { main } from "../../../src/cli/main.js";
import { buildPlan } from "../../../src/cli/setup/plan.js";
import { answerPlan, NO_ANSWERS } from "../../../src/cli/setup/questions.js";
import {
  ALL_NAMED_E2E,
  capture,
  cezarionShaped,
  cleanupFixtures,
  harnessEnv,
  json,
  SLOW_ONLY_E2E,
  squealShaped,
} from "./fixture.js";

/*
 * Spec 005 D3, "Slow tests and build-output tests", row 005-12: the
 * candidates match `research/wave-0-checks.md` 7's table on fixtures of its
 * two repositories. Task 004-81 (004 D5 as amended 2026-10-18): no artifact
 * is proposed, asked about or called outdated; row 005-70 proposes the
 * runner's `exclude` instead (`exclude-proposal.test.ts`).
 */

afterEach(cleanupFixtures);

const NODE_MODULES = fileURLToPath(new URL("../../../node_modules", import.meta.url));

const plan = (root: string) => buildPlan(root, { env: harnessEnv() });

describe("this repository's shape", () => {
  it("finds test/e2e exactly, an exclude candidate and no artifact one", async () => {
    const root = squealShaped();
    const { slow } = await plan(root);
    expect(slow.groups[0]?.buildOutputs?.map((o) => o.path)).toEqual(["plugins/codex/dist"]);
    // Wave 13 B1: shipped-plugin names no build output, so only plugin-copy is excluded.
    expect(slow.groups[0]?.exclude).toEqual({
      globs: ["test/e2e/plugin-copy.test.ts"],
      into: [{ runner: "vitest", glob: "test/e2e/plugin-copy.test.ts" }],
      kept: ["test/e2e/shipped-plugin.test.ts"],
    });
    const { buildOutputs: _, exclude: __, ...group } = slow.groups[0] ?? {};
    expect({ ...slow, groups: [group] }).toEqual({
      unresolvedScripts: [],
      groups: [
        {
          dir: "test/e2e",
          files: ["test/e2e/plugin-copy.test.ts", "test/e2e/shipped-plugin.test.ts"],
          reasons: ["under a directory named e2e"],
          defaultSlow: true,
          declaredSlow: false,
          declaredInputs: ["plugins/claude-code/**", "plugins/codex/**"],
        },
      ],
    });
  });

  it("takes no group from a fixture package's own scripts", async () => {
    const root = squealShaped({
      "test/fixtures/e2e/demo/package.json": json({
        scripts: { "test:package": "node --test test/e2e/*.test.ts" },
      }),
      "test/fixtures/e2e/demo/test/e2e/cli.test.ts": "\n",
    });
    expect((await plan(root)).slow.groups.map((g) => g.dir)).toEqual(["test/e2e"]);
  });

  it("names no artifact, and says the config lacks the slow key or, for an exclude candidate, vitest.exclude", async () => {
    for (const [files, keys] of [
      [SLOW_ONLY_E2E, ["slow"]],
      [ALL_NAMED_E2E, ["vitest.exclude"]],
      // Wave 13 B1: a partial exclude leaves slow candidates too; row 005-147 keeps it by default.
      [{}, ["slow"]],
    ] as const) {
      const { io, out } = capture(squealShaped(files));
      expect(await main(["setup", "--check"], io)).toBe(1);
      expect(out.stdout).not.toContain("artifact");
      const lines = keys.map((key) => `  squeal.config.json has no "${key}" key\n`).join("");
      expect(out.stdout).toContain(`Outdated:\n${lines}`);
    }
  });

  it("--check calls a declared slow group with no artifact input nothing outdated", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        slow: { include: ["test/e2e/**/*.test.ts"] },
        inputs: { "test/e2e/*.test.ts": ["test/fixtures/e2e/**"] },
      }),
    });
    const facts = await plan(root);
    expect(facts.slow.groups[0]).toMatchObject({ declaredSlow: true });
    expect(facts.outdated).toEqual([]);
    const { io } = capture(root);
    expect(await main(["setup", "--check"], io)).toBe(0);
  });
});

describe("cezarion's shape", () => {
  it("finds the e2e group and a test/unit group not slow by default", async () => {
    const root = cezarionShaped();
    const { slow } = await plan(root);
    expect(slow.unresolvedScripts).toEqual([".:test:e2e = sh .ai/scripts/e2e.sh"]);
  });

  it("leaves fixture and docs packages' scripts out of the unresolved ones (row 005-150)", async () => {
    const script = json({ scripts: { "test:package": "sh run-tests.sh" } });
    const root = cezarionShaped({
      "docs/specifications/001-x/fixture/package.json": script,
      "test/fixtures/demo/package.json": script,
      "packages/__fixtures__/demo/package.json": script,
      "packages/web/package.json": script,
    });
    const { slow } = await plan(root);
    expect(slow.unresolvedScripts).toEqual([
      ".:test:e2e = sh .ai/scripts/e2e.sh",
      "packages/web:test:package = sh run-tests.sh",
    ]);
    expect(slow.groups.map((g) => [g.dir, g.files.length, g.defaultSlow])).toEqual([
      ["packages/cezar/test/e2e", 2, true],
      ["packages/cezar/test/unit", 1, false],
    ]);
    const [e2e, unit] = slow.groups;
    expect(e2e?.reasons).toEqual([
      "under a directory named e2e",
      "run by npm script .:test:package",
      "run by npm script packages/cezar:test:package",
      "node:test project test:package",
    ]);
    expect(unit?.reasons).toEqual(["node:test project test:unit"]);
  });
});

// 005 D3 as amended 2026-12-04, 019 D1: a `checks` group already says when its files run;
// a node:test group's case is in exclude-proposal.test.ts, a node:test-exempt file.
describe("test files a checks group owns", () => {
  const BROWSER = { name: "browser", runner: "vitest", at: "manual" } as const;

  it("are no slow candidates, and --check asks for no slow key or exclude", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        checks: [{ ...BROWSER, tests: ["test/e2e/*.test.ts"], limits: { maxParallel: 1 } }],
        inputs: { "test/e2e/*.test.ts": ["plugins/claude-code/**", "plugins/codex/**"] },
      }),
    });
    const facts = await plan(root);
    expect(facts.slow.groups).toEqual([]);
    expect(facts.config.missingKeys).not.toContain("slow");
    expect(facts.config.missingKeys).not.toContain("vitest.exclude");
    const { io, out } = capture(root);
    await main(["setup", "--check"], io);
    expect(out.stdout).not.toContain('has no "slow" key');
    expect(out.stdout).not.toContain('has no "vitest.exclude" key');
  });

  it("leave the files its tests globs do not match as candidates", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        checks: [{ ...BROWSER, tests: ["test/e2e/shipped-*.test.ts"] }],
      }),
    });
    const { slow } = await plan(root);
    expect(slow.groups.map((g) => g.files)).toEqual([["test/e2e/plugin-copy.test.ts"]]);
  });

  // Review wave-39 B2: Vitest's own listing says which project lists each file.
  const PROJECTS = [
    `export default { test: { projects: [`,
    `  { test: { name: "e2e", include: ["test/e2e/*.test.ts"] } },`,
    `  { test: { name: "unit", include: ["test/cli/*.test.ts"] } },`,
    `] } };`,
    "",
  ].join("\n");

  /** `squealShaped` with a real Vitest and the projects `e2e` and `unit`. */
  function workspace(checks: readonly Record<string, unknown>[]): string {
    const root = squealShaped({
      "vitest.config.ts": PROJECTS,
      "squeal.config.json": json({ checks }),
    });
    symlinkSync(NODE_MODULES, join(root, "node_modules"));
    return root;
  }

  it("a Vitest group naming a project without tests globs owns every file that project lists", async () => {
    const root = workspace([{ ...BROWSER, project: "e2e" }]);
    const facts = await plan(root);
    expect(facts.runners.vitestProjects).toEqual(["e2e", "unit"]);
    expect(facts.slow.groups).toEqual([]);
    expect(facts.outdated).not.toContain('squeal.config.json has no "slow" key');
  });

  it("a group naming another project claims none of e2e's files, its tests globs overlapping", async () => {
    const root = workspace([{ ...BROWSER, project: "unit", tests: ["test/**/*.test.ts"] }]);
    const facts = await plan(root);
    expect(facts.slow.groups.map((g) => g.files)).toEqual([
      ["test/e2e/plugin-copy.test.ts", "test/e2e/shipped-plugin.test.ts"],
    ]);
    expect(facts.outdated).toContain('squeal.config.json has no "slow" key');
  });
});

describe("the setup wizard asks no input question (004-81)", () => {
  it.each([
    ["this repository's shape", squealShaped],
    ["cezarion's shape", cezarionShaped],
  ])("%s: every default taken, it asks only whether each group is slow", async (_, shaped) => {
    const texts: string[] = [];
    const answers = await answerPlan(await plan(shaped()), NO_ANSWERS, async (q) => {
      texts.push(q.text);
      return 0;
    });
    expect(texts.some((text) => text.includes("artifact"))).toBe(false);
    expect(answers.inputs).toEqual([]);
  });
});
