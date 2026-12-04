import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { main } from "../../../src/cli/main.js";
import { formatPlan } from "../../../src/cli/setup/format.js";
import { buildPlan, type SetupPlan } from "../../../src/cli/setup/plan.js";
import { readRepoFacts } from "../../../src/cli/setup/repo.js";
import { readRunners } from "../../../src/cli/setup/runners.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import type { AbsolutePath, RevisionNumber } from "../../../src/core/types/common.js";
import type { CheckKey } from "../../../src/core/types/keys.js";
import { git } from "../../hash/git-repo.js";
import { state } from "../../status/helpers.js";
import {
  capture,
  cleanupFixtures,
  harnessEnv,
  json,
  squealShaped,
  TOOLKIT_PYTEST,
  toolkitShaped,
} from "./fixture.js";

/*
 * Rows 005-79 and 005-80, 005 D3 step 2 as amended 2026-10-22: the plan
 * lists Vitest as 003 D7 detects it, and names what the config leaves out or
 * runs twice, each with its fix, without changing `--check`'s exit status.
 */

afterEach(cleanupFixtures);

async function run(root: string, args: readonly string[]) {
  const { io, out } = capture(root);
  const code = await main(["setup", ...args], io);
  return { code, stdout: out.stdout };
}

async function planJson(root: string): Promise<SetupPlan> {
  const { code, stdout } = await run(root, ["--plan", "--json"]);
  expect(code).toBe(0);
  return JSON.parse(stdout) as SetupPlan;
}

const lines = (text: string) => text.split("\n");

const REFUSED =
  'script "test:node" in package.json is not `node [flags...] --test <globs...>` (a chain); add its nodeTest entry by hand from the template below';

describe("the plan on a repository shaped like the client monorepo of rows 005-79 and 005-80", () => {
  it("lists no Vitest, and names the one below the root with why and the fix", async () => {
    const root = toolkitShaped();
    const { stdout } = await run(root, ["--plan"]);
    expect(lines(stdout)).toContain("Runners: pytest root, pytest plugin-tools-a");
    const named = lines(stdout).filter((line) => line.includes("tools/generator"));
    expect(named).toHaveLength(1);
    // Review 0.1.263 N1: the prefix says "not run" once.
    expect(named[0]).toMatch(/^ {2}not run: Vitest in tools\/generator: Squeal loads/);
    expect(named[0]).toContain("loads Vitest from the root only");
    expect(named[0]).toContain("projects name tools/generator");
    expect(named[0]).toContain("vitest to the root package.json");
    const plan = await planJson(root);
    expect(plan.runners).toMatchObject({ vitest: false, vitestBelowRoot: ["tools/generator"] });
  });

  it("shows the seed's note and template for the refused test:node while nodeTest is empty", async () => {
    const root = toolkitShaped();
    const { stdout } = await run(root, ["--plan"]);
    expect(stdout).toContain(`  not run: ${REFUSED}\n`);
    expect(stdout).toContain('"<test-file glob>"');
    const plan = await planJson(root);
    expect(plan.runners.nodeTestLeftOut).toEqual({
      notes: [REFUSED],
      templates: [{ name: "test:node", argv: [], include: ["<test-file glob>"] }],
    });
  });

  it("names a script the seed would take as left out while nodeTest is empty", async () => {
    const root = toolkitShaped({
      "package.json": json({
        scripts: { "test:scripts": "node --test .github/scripts/*.test.js" },
      }),
    });
    const plan = await planJson(root);
    expect(plan.runners.nodeTest).toEqual([]);
    expect(plan.runners.nodeTestLeftOut).toEqual({
      notes: [
        'script "test:scripts" in package.json runs node --test, and squeal.config.json declares no node:test project; add its nodeTest entry from the template below',
      ],
      templates: [{ name: "test:scripts", argv: [], include: [".github/scripts/*.test.js"] }],
    });
  });

  it("hides the refusal once the config declares a node:test project", async () => {
    const declared = [{ name: "scripts", include: [".github/scripts/*.test.js"] }];
    const root = toolkitShaped({
      "squeal.config.json": json({ nodeTest: declared, pytest: TOOLKIT_PYTEST }),
    });
    const { stdout } = await run(root, ["--plan"]);
    expect(stdout).not.toContain("test:node");
    expect((await planJson(root)).runners.nodeTestLeftOut).toEqual({ notes: [], templates: [] });
  });

  it("names the test files both pytest projects select, with the fix, on one line", async () => {
    const root = toolkitShaped();
    const { stdout } = await run(root, ["--plan"]);
    const twice = lines(stdout).filter((line) => line.startsWith("  run twice: "));
    expect(twice).toEqual([
      '  run twice: 2 test files that pytest projects "root" and "plugin-tools-a" both select; to run each once, add "plugin-tools/a/**" to the exclude of pytest project "root"',
    ]);
    expect((await planJson(root)).runners.pytestOverlaps).toEqual([
      {
        projects: ["root", "plugin-tools-a"],
        testFiles: 2,
        fix: 'add "plugin-tools/a/**" to the exclude of pytest project "root"',
      },
    ]);
  });

  it("never offers a directory exclude that drops files only the outer project selects", async () => {
    // Review 0.1.263 B1: plugin-tools/a/integration is the root's alone; excluding
    // "plugin-tools/a/**" from the root would stop running it anywhere.
    const root = toolkitShaped({ "plugin-tools/a/integration/test_flow.py": "\n" });
    expect((await planJson(root)).runners.pytestOverlaps).toEqual([
      {
        projects: ["root", "plugin-tools-a"],
        testFiles: 2,
        fix: 'keep each test file in one project: narrow the include of pytest project "root" or add the shared files to its exclude',
      },
    ]);
  });

  it("never offers it either when the nested project's exclude leaves a file to the outer one", async () => {
    const [outer, nested] = TOOLKIT_PYTEST;
    const pytest = [outer, { ...nested, exclude: ["tests/test_two.py"] }];
    const root = toolkitShaped({ "squeal.config.json": json({ nodeTest: [], pytest }) });
    expect((await planJson(root)).runners.pytestOverlaps).toEqual([
      {
        projects: ["root", "plugin-tools-a"],
        testFiles: 1,
        fix: 'keep each test file in one project: narrow the include of pytest project "root" or add the shared files to its exclude',
      },
    ]);
  });

  it("offers a directory exclude that, applied, runs every test file once and loses none", async () => {
    const before = await planJson(toolkitShaped());
    expect(before.runners.pytestOverlaps?.[0]?.fix).toBe(
      'add "plugin-tools/a/**" to the exclude of pytest project "root"',
    );
    const [outer, nested] = TOOLKIT_PYTEST;
    const pytest = [{ ...outer, exclude: ["plugin-tools/a/**"] }, nested];
    const after = await planJson(
      toolkitShaped({ "squeal.config.json": json({ nodeTest: [], pytest }) }),
    );
    expect(after.runners.pytestOverlaps).toEqual([]);
    expect(after.warmup.paths).toBe(before.warmup.paths);
    expect(after.warmup.testFiles).toBe(after.warmup.paths);
  });

  it("asks either of two projects in one directory to give the shared files up", async () => {
    const pytest = [
      { name: "unit", include: ["tests/**/test_*.py"] },
      { name: "all", include: ["**/test_*.py"] },
    ];
    const root = toolkitShaped({ "squeal.config.json": json({ nodeTest: [], pytest }) });
    expect((await planJson(root)).runners.pytestOverlaps).toEqual([
      {
        projects: ["unit", "all"],
        testFiles: 1,
        fix: 'keep each test file in one project: narrow the include of pytest project "all" or add the shared files to its exclude',
      },
    ]);
  });

  it("estimates the warm-up per project and test file, Vitest below the root left out", async () => {
    const plan = await planJson(toolkitShaped());
    // root: tests/test_root.py and plugin-tools/a's two; plugin-tools-a: its two.
    expect(plan.warmup).toMatchObject({ testFiles: 5, paths: 3, withoutCurrentResult: 5 });
  });

  it("counts the warm-up per project and test file from the store, never below zero", async () => {
    const root = toolkitShaped();
    const id = worktreeIdFor(root);
    const store = openStore(join(root, ".git"), { busyTimeoutMs: 10_000 });
    if (isStoreOpenFailure(store)) throw new Error(`open failed: ${JSON.stringify(store)}`);
    const listed = [
      ["root", "tests/test_root.py"],
      ["root", "plugin-tools/a/tests/test_one.py"],
      ["plugin-tools-a", "plugin-tools/a/tests/test_one.py"],
    ] as const;
    try {
      store.testFileKeys.upsertMany(
        listed.map(([project, path]) => ({
          worktreeId: id,
          testFile: { project, path: path as never },
          key: `key-${project}-${path}` as CheckKey,
          revision: 1 as RevisionNumber,
          pending: null,
        })),
      );
      store.knownStates.upsertMany(
        listed.map(([project, path]) =>
          state(id, { kind: "file", project, testPath: path as never }),
        ),
      );
    } finally {
      store.close();
    }
    const plan = await planJson(root);
    expect(plan.warmup).toEqual({
      source: "store",
      testFiles: 3,
      paths: 2,
      withoutCurrentResult: 0,
    });
    const { stdout } = await run(root, ["--plan"]);
    expect(stdout).toContain(
      "Warm-up: runs all 3 test files, one run per project and file (2 paths), 0 without a current result\n",
    );
  });

  it("leaves --check's exit status to what is outdated", async () => {
    const root = toolkitShaped();
    expect((await run(root, ["--check"])).code).toBe(0);
    const { code, stdout } = await run(root, ["--check", "--json"]);
    expect(code).toBe(0);
    const plan = JSON.parse(stdout) as SetupPlan;
    expect(plan.outdated).toEqual([]);
    expect(plan.runners.vitestBelowRoot).toEqual(["tools/generator"]);
  });
});

describe("the plan on a repository with Vitest at the root", () => {
  it("prints the runners and the warm-up as before, with nothing left out", async () => {
    const root = squealShaped();
    const { stdout } = await run(root, ["--plan"]);
    expect(lines(stdout)).toContain("Runners: Vitest");
    expect(stdout).not.toMatch(/not run: |run twice: /);
    expect(stdout).toContain(
      "Warm-up: runs all 3 test files, 3 without a current result (estimated: no daemon has listed them)\n",
    );
    const plan = await planJson(root);
    expect(plan.runners).toMatchObject({
      vitest: true,
      vitestBelowRoot: [],
      nodeTestLeftOut: { notes: [], templates: [] },
      pytestOverlaps: [],
    });
    expect(git(root, ["status", "--porcelain"])).toBe("");
  });
});

describe("row 005-147: the Vitest projects Vitest listed", () => {
  it("passes the listed projects through, and prints them and a listed warm-up", async () => {
    const root = squealShaped();
    const facts = await readRepoFacts(root as AbsolutePath);
    const listed = {
      ...facts,
      testFiles: { ...facts.testFiles, source: "vitest" as const, projects: ["e2e", "unit"] },
    };
    const none = { projects: [], leftOut: { notes: [], templates: [] } };
    expect(readRunners(listed, none, []).vitestProjects).toEqual(["e2e", "unit"]);
    expect(readRunners(facts, none, []).vitestProjects).toEqual([]);

    const plan = await buildPlan(root, { env: harnessEnv() });
    const text = formatPlan({
      ...plan,
      runners: { ...plan.runners, vitestProjects: ["e2e", "unit"] },
      warmup: { ...plan.warmup, source: "vitest" },
    });
    expect(lines(text)).toContain("Runners: Vitest (projects e2e, unit)");
    expect(text).toContain(
      "Warm-up: runs all 3 test files, 3 without a current result (listed by Vitest; no daemon has run them here)\n",
    );
  });
});
