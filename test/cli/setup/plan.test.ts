import { mkdirSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { main } from "../../../src/cli/main.js";
import { blockText } from "../../../src/cli/setup/block.js";
import { buildPlan, type SetupPlan } from "../../../src/cli/setup/plan.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import type { AbsolutePath, RevisionNumber } from "../../../src/core/types/common.js";
import type { CheckKey } from "../../../src/core/types/keys.js";
import { git, initRepo } from "../../hash/git-repo.js";
import { installJest } from "../../helpers/jest-env.js";
import { open } from "../../store/helpers.js";
import {
  capture,
  cleanupFixtures,
  harnessEnv,
  json,
  SLOW_ONLY_E2E,
  scratch,
  squealShaped,
} from "./fixture.js";

/* Spec 005 D3 step 2, row 005-12: `squeal setup --plan [--json]` reads and writes nothing. */

afterEach(cleanupFixtures);

async function planJson(root: string, env = harnessEnv()): Promise<SetupPlan> {
  const { io, out } = capture(root, env);
  expect(await main(["setup", "--plan", "--json"], io)).toBe(0);
  return JSON.parse(out.stdout) as SetupPlan;
}

describe("squeal setup --plan --json", () => {
  it("reports the facts of a repository shaped like this one", async () => {
    const root = squealShaped();
    const plan = await planJson(root);
    expect(plan).toMatchObject({
      schemaVersion: 1,
      root,
      harnesses: [
        { id: "claude-code", onPath: false, plugin: null },
        { id: "codex", onPath: false, plugin: null },
      ],
      runners: { vitest: true, nodeTest: [] },
      config: {
        path: "squeal.config.json",
        exists: true,
        tracked: true,
        elsewhere: null,
        problems: [],
      },
      codexTrust: { state: "not-checked", command: "squeal init --harness codex --trust" },
      // The Vitest config's include and exclude, read as text: the fixture tree is excluded.
      warmup: { source: "config-text", testFiles: 3, withoutCurrentResult: 3 },
    });
    expect(git(root, ["status", "--porcelain"])).toBe("");
  });

  it("finds the harnesses on the PATH and the plugin a session here loads", async () => {
    const root = squealShaped();
    const env = harnessEnv(["claude", "codex"]);
    const plugins = join(env.HOME as string, ".claude", "plugins");
    mkdirSync(plugins, { recursive: true });
    writeFileSync(
      join(plugins, "installed_plugins.json"),
      json({
        version: 2,
        plugins: {
          "squeal@hearsay": [
            { scope: "project", projectPath: "/elsewhere", version: "0.1.140" },
            { scope: "project", projectPath: root, version: "0.1.132" },
            { scope: "user", version: "0.1.131" },
          ],
        },
      }),
    );
    for (const v of ["0.1.9", "0.1.131", "0.1.12"]) {
      mkdirSync(join(env.HOME as string, ".codex/plugins/cache/hearsay/squeal", v), {
        recursive: true,
      });
    }
    const plan = await planJson(root, env);
    expect(plan.harnesses).toMatchObject([
      { id: "claude-code", onPath: true, plugin: { version: "0.1.132", scope: "project" } },
      { id: "codex", onPath: true, plugin: { version: "0.1.131", scope: "user" } },
    ]);
  });

  it("names install commands for a harness on the PATH without the plugin", async () => {
    const root = squealShaped();
    const { io, out } = capture(root, harnessEnv(["codex"]));
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain("codex: on the PATH, plugin not installed");
    expect(out.stdout).toContain("install: codex plugin add squeal@hearsay");
    expect(out.stdout).not.toContain("install: claude");
  });

  it("calls a missing config, an untracked one and one only in the main checkout outdated", async () => {
    const root = squealShaped();
    git(root, ["rm", "-q", "--cached", "squeal.config.json"]);
    git(root, ["commit", "-q", "-m", "untrack"]);
    expect((await planJson(root)).outdated).toEqual([
      "squeal.config.json is not tracked by git: other worktrees run on defaults",
      // Row 005-70: plugin-copy names plugins/codex/dist, so it is an exclude candidate;
      // wave 13 B1: shipped-plugin names none, so it stays a slow candidate. Row 005-147:
      // a partial exclude is kept by default, so no "vitest.exclude" key is missing.
      'squeal.config.json has no "slow" key',
    ]);

    const worktree = join(scratch("squeal-setup-wt-"), "wt");
    git(root, ["worktree", "add", "-q", worktree]);
    const other = await planJson(worktree);
    expect(other.config).toMatchObject({
      exists: false,
      elsewhere: join(root, "squeal.config.json"),
    });
    expect(other.outdated).toEqual([
      `squeal.config.json is only in ${join(root, "squeal.config.json")}: this worktree runs on defaults`,
    ]);

    rmSync(join(root, "squeal.config.json"));
    expect((await planJson(root)).outdated).toEqual([
      "squeal.config.json is missing: worktrees run on defaults",
    ]);
  });

  it("names node:test projects squeal init would seed, and the missing key", async () => {
    const root = squealShaped({
      "package.json": json({ name: "squeal", workspaces: ["packages/*"] }),
      "packages/demo/package.json": json({
        name: "demo",
        scripts: { "test:unit": "node --test test/unit/*.test.js" },
      }),
    });
    const plan = await buildPlan(root, { env: harnessEnv() });
    expect(plan.runners.nodeTest).toEqual([
      { name: "test:unit", cwd: "packages/demo", include: ["test/unit/*.test.js"], source: "seed" },
    ]);
    // test/e2e is partly an exclude candidate, kept by default (row 005-147): no vitest.exclude.
    expect(plan.config.missingKeys).toEqual(["nodeTest", "slow"]);
    const slowOnly = await buildPlan(
      squealShaped({
        ...SLOW_ONLY_E2E,
        "package.json": json({ name: "squeal", workspaces: ["packages/*"] }),
      }),
      { env: harnessEnv() },
    );
    expect(slowOnly.config.missingKeys).toEqual(["slow"]);
  });

  // Row 005-161: the plan names setup's suggested answer and how `--slow none` declines it.
  it("words an undeclared slow group's default as setup's suggestion", async () => {
    const root = squealShaped(SLOW_ONLY_E2E);
    const { io, out } = capture(root, harnessEnv());
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain(
      "    not declared slow; setup suggests slow; --slow none keeps it unmarked; inputs:",
    );
    expect(out.stdout).not.toMatch(/default (not )?slow/);
  });
});

describe("squeal setup --check and usage", () => {
  it("exits 1 when anything is outdated, 0 when nothing is", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        slow: { include: ["test/e2e/**/*.test.ts"] },
        inputs: { "test/e2e/*.test.ts": ["plugins/**"] },
      }),
    });
    const ok = capture(root);
    expect(await main(["setup", "--check"], ok.io)).toBe(0);
    expect(ok.out.stdout).toContain("Nothing is outdated.");
    rmSync(join(root, "squeal.config.json"));
    const stale = capture(root);
    expect(await main(["setup", "--check"], stale.io)).toBe(1);
    expect(stale.out.stdout).toContain("Outdated:\n  squeal.config.json is missing");
  });

  it("exits 1 for a tracked config that does not parse or fails validation (review 005-13 S1)", async () => {
    for (const [text, problem] of [
      ["{ invalid\n", "squeal.config.json: not valid JSON"],
      [json({ slwo: {} }), 'squeal.config.json: unknown key "slwo"'],
    ] as const) {
      const root = squealShaped({ "squeal.config.json": text });
      const { io, out } = capture(root);
      expect(await main(["setup", "--check"], io), text).toBe(1);
      expect(out.stdout).toContain(`Outdated:\n  ${problem}`);
      expect(out.stdout).not.toContain("Nothing is outdated.");
    }
  });

  it("says why a gate line is not offered for rewording, and lists what is no gate", async () => {
    const root = squealShaped({
      "CLAUDE.md":
        "```\nnpm test\n```\nRun `CI=1 npm test`.\nThe `npm test` command runs the unit suite.\n",
    });
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    // Row 005-55: a fenced command and a description are mentions, not gates.
    expect(out.stdout).toContain(
      [
        "  CLAUDE.md:4: Run `CI=1 npm test`.",
        "    runs more than the test command: `CI=1 npm test`: reword it by hand",
        "  The test command where it is no gate (not offered as edits):",
        "    .claude/skills/worker/SKILL.md:1: Run `npx vitest run` and paste it.",
        "    CLAUDE.md:2: npm test",
        "    CLAUDE.md:5: The `npm test` command runs the unit suite.",
      ].join("\n"),
    );
  });

  // Row 005-47: cezar's hand-written Squeal paragraph, beside which setup said "no Squeal block".
  it("names a file that already holds Squeal instructions outside the block", async () => {
    const root = squealShaped({
      "CLAUDE.md": [
        "# Agents",
        "",
        "**If Squeal is installed and validating this worktree, use it for iteration.**",
        "Do not duplicate those background runs with `npm test`,",
        "`npm run test:e2e`, or `npm run test:changed`.",
        "",
      ].join("\n"),
    });
    const plan = await planJson(root);
    expect(plan.squealMentions).toEqual([
      {
        file: "CLAUDE.md",
        line: 3,
        text: "**If Squeal is installed and validating this worktree, use it for iteration.**",
      },
    ]);
    expect(plan.gates).toEqual([]);
    expect(plan.mentions).toContainEqual({
      file: "CLAUDE.md",
      line: 4,
      text: "Do not duplicate those background runs with `npm test`,",
    });
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain(
      "no Squeal block\n    Squeal already named outside the block, line 3: **If Squeal is installed",
    );
    // The managed block itself is not a mention of Squeal.
    const blocked = squealShaped({ "CLAUDE.md": `# Agents\n\n${blockText()}` });
    expect((await planJson(blocked)).squealMentions).toEqual([]);
  });

  it("takes --plan or --check with --json alone, and setup's own flags without them", async () => {
    const root = squealShaped();
    for (const args of [
      ["--plan", "--force"],
      ["--plan", "--yes"],
      ["--plan", "--check"],
      ["--json"],
      ["--yes", "--harness", "pi"],
      ["--force"],
    ]) {
      const { io, out } = capture(root);
      expect(await main(["setup", ...args], io), args.join(" ")).toBe(2);
      expect(out.stderr).toContain("squeal setup --plan [--json]");
    }
    expect(git(root, ["status", "--porcelain"])).toBe("");
  });

  it("exits 1 outside a git worktree", async () => {
    const { io, out } = capture("/");
    expect(await main(["setup", "--plan"], io)).toBe(1);
    expect(out.stderr).toContain("is not inside a git worktree");
  });
});

describe("row 005-147: checks and lint in the plan", () => {
  const CHECKS = [
    { name: "e2e", at: "manual", runner: "vitest", tests: ["test/e2e/**"] },
    { name: "dead", at: "stop", runner: "vitest", tests: ["test/nowhere/**"] },
    { name: "lint-stop", at: "stop", lint: ["oxlint"] },
  ];

  it("names the checks groups and the linters, and calls a dead checks tests glob outdated", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        slow: { include: ["test/e2e/**/*.test.ts"] },
        lint: { enabled: true, tools: ["oxlint"] },
        checks: CHECKS,
      }),
      ".oxlintrc.json": "{}\n",
      "packages/app/eslint.config.mjs": "export default [];\n",
      "packages/b/eslint.config.js": "export default [];\n",
      "packages/c/eslint.config.js": "export default [];\n",
      "packages/d/eslint.config.js": "export default [];\n",
    });
    mkdirSync(join(root, "node_modules/oxlint"), { recursive: true });
    writeFileSync(join(root, "node_modules/oxlint/package.json"), json({ name: "oxlint" }));
    const plan = await planJson(root);
    expect(plan.checks).toEqual([
      { name: "e2e", at: "manual", kind: "tests" },
      { name: "dead", at: "stop", kind: "tests" },
      { name: "lint-stop", at: "stop", kind: "lint" },
    ]);
    expect(plan.lint).toEqual({
      enabled: true,
      configuredTools: ["oxlint"],
      detected: [
        {
          tool: "eslint",
          installed: false,
          configFiles: [
            "packages/app/eslint.config.mjs",
            "packages/b/eslint.config.js",
            "packages/c/eslint.config.js",
            "packages/d/eslint.config.js",
          ],
        },
        { tool: "oxlint", installed: true, configFiles: [".oxlintrc.json"] },
      ],
    });
    expect(plan.outdated).toEqual([
      'squeal.config.json: the tests glob of checks group "dead" "test/nowhere/**" selects no test file',
    ]);
    const { io, out } = capture(root);
    expect(await main(["setup", "--check"], io)).toBe(1);
    expect(out.stdout).toContain(
      "Checks: e2e (tests, at manual), dead (tests, at stop), lint-stop (lint, at stop)\n" +
        "Lint: on for oxlint; eslint not installed, config packages/app/eslint.config.mjs, packages/b/eslint.config.js, packages/c/eslint.config.js, and 1 more; oxlint installed, config .oxlintrc.json\n",
    );
  });

  it("prints no checks line without checks, and lint off by default", async () => {
    const root = squealShaped();
    const plan = await planJson(root);
    expect(plan.checks).toEqual([]);
    expect(plan.lint?.enabled).toBe(false);
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).not.toContain("Checks:");
    expect(out.stdout).toContain("Lint: off; eslint not installed; oxlint not installed\n");
  });
});

describe("row 005-150: node:test argv and exclude in the plan", () => {
  it("keeps a seeded project's flags, and leaves empty argv and exclude out", async () => {
    const root = squealShaped({
      "package.json": json({ name: "squeal", workspaces: ["packages/*"] }),
      "packages/demo/package.json": json({
        name: "demo",
        scripts: {
          "test:unit": "node --import tsx --test test/unit/*.test.ts",
          "test:plain": "node --test test/plain/*.test.js",
        },
      }),
    });
    const plan = await planJson(root);
    expect(plan.runners.nodeTest).toEqual([
      {
        name: "test:unit",
        cwd: "packages/demo",
        include: ["test/unit/*.test.ts"],
        argv: ["--import", "tsx"],
        source: "seed",
      },
      {
        name: "test:plain",
        cwd: "packages/demo",
        include: ["test/plain/*.test.js"],
        source: "seed",
      },
    ]);
  });

  it("keeps a configured project's argv and exclude", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        nodeTest: [
          {
            name: "unit",
            argv: ["--import", "tsx"],
            include: ["test/**/*.test.ts"],
            exclude: ["test/e2e/**"],
          },
          { name: "bare", include: ["bare/*.test.js"] },
        ],
      }),
    });
    const plan = await planJson(root);
    expect(plan.runners.nodeTest).toEqual([
      {
        name: "unit",
        cwd: "",
        include: ["test/**/*.test.ts"],
        argv: ["--import", "tsx"],
        exclude: ["test/e2e/**"],
        source: "config",
      },
      { name: "bare", cwd: "", include: ["bare/*.test.js"], source: "config" },
    ]);
  });
});

describe("row 005-150: a linter installed without a config", () => {
  it("prints (no config) for it, and the other lines as before", async () => {
    const root = squealShaped({ ".oxlintrc.json": "{}\n" });
    for (const tool of ["eslint", "oxlint"]) {
      mkdirSync(join(root, `node_modules/${tool}`), { recursive: true });
      writeFileSync(join(root, `node_modules/${tool}/package.json`), json({ name: tool }));
    }
    const plan = await planJson(root);
    expect(plan.lint?.detected).toEqual([
      { tool: "eslint", installed: true, configFiles: [] },
      { tool: "oxlint", installed: true, configFiles: [".oxlintrc.json"] },
    ]);
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain(
      "Lint: off; eslint installed (no config); oxlint installed, config .oxlintrc.json\n",
    );
  });
});

describe("row 005-152: installed linters and container readiness in the plan", () => {
  const install = (root: string, tool: string) => {
    mkdirSync(join(root, "node_modules", tool), { recursive: true });
    writeFileSync(join(root, "node_modules", tool, "package.json"), json({ name: tool }));
  };

  it("names only the configured linters installed as on, the rest not installed", async () => {
    const root = squealShaped({
      "squeal.config.json": json({ lint: { enabled: true, tools: ["eslint", "oxlint"] } }),
      "eslint.config.mjs": "export default [];\n",
    });
    install(root, "eslint");
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain(
      "Lint: on for eslint; eslint installed, config eslint.config.mjs; oxlint not installed\n",
    );
  });

  it("names the configured linters when none is installed", async () => {
    const root = squealShaped({
      "squeal.config.json": json({ lint: { enabled: true, tools: ["eslint", "oxlint"] } }),
    });
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain("Lint: on for eslint, oxlint; eslint not installed;");
  });

  it("lists each declared container target and whether this machine allows it", async () => {
    const root = squealShaped({
      "squeal.config.json": json({
        containers: {
          backend: { image: "saas/backend", network: "{composeProject}_default" },
          workers: { image: "saas/workers" },
        },
        slow: { include: ["test/e2e/**"] },
      }),
    });
    const env = harnessEnv();
    const consent = join(env.HOME as string, ".config", "squeal", "containers.json");
    mkdirSync(join(consent, ".."), { recursive: true });
    writeFileSync(consent, json({ allow: { [root]: { enabled: true, targets: ["workers"] } } }));
    const plan = await planJson(root, env);
    expect(plan.containers).toEqual([
      {
        name: "backend",
        image: "saas/backend",
        network: "{composeProject}_default",
        consented: false,
      },
      { name: "workers", image: "saas/workers", consented: true },
    ]);
    const { io, out } = capture(root, env);
    const code = await main(["setup", "--check"], io);
    expect(out.stdout.split("Outdated:")[1] ?? "").toBe("");
    expect(code).toBe(0);
    expect(out.stdout).toMatch(
      /\nLint: off;[^\n]*\nContainers: backend \(image saas\/backend, not allowed in ~\/\.config\/squeal\/containers\.json\), workers \(image saas\/workers, allowed\)\n/,
    );
  });

  it("prints no containers line and lists none without declared targets", async () => {
    const root = squealShaped();
    const plan = await planJson(root);
    expect(plan.containers).toEqual([]);
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).not.toContain("Containers:");
  });
});

// Row 005-156: a daemon's listing holds no file of a container project whose target is not
// allowed (spec 027 D4.2); the warm-up names those tracked files beside its count.
describe("row 005-156: unlisted container files in the warm-up", () => {
  const PY = "def test_a():\n    assert True\n";
  const CONFIG = {
    containers: { workers: { image: "saas/workers" }, api: { image: "saas/api" } },
    pytest: [
      { name: "workers", cwd: "workers", include: ["tests/**/test_*.py"], container: "workers" },
      { name: "api", cwd: "api", include: ["test_*.py"], container: "api" },
    ],
  };
  const FILES = {
    "squeal.config.json": json(CONFIG),
    "workers/tests/test_a.py": PY,
    "workers/tests/test_b.py": PY,
    "api/test_c.py": PY,
  };

  /** Lists `files` in the store as a daemon would, each of `project` ("" Vitest). */
  function listed(root: string, files: readonly [string, string][]) {
    const store = open(join(root, ".git"));
    const id = worktreeIdFor(root as AbsolutePath);
    store.testFileKeys.upsertMany(
      files.map(([path, project]) => ({
        worktreeId: id,
        testFile: { project: project as never, path: path as never },
        key: `key-${path}` as CheckKey,
        revision: 1 as RevisionNumber,
        pending: null,
      })),
    );
    store.close();
  }

  it("counts the tracked files of container projects the store lists none of", async () => {
    const root = squealShaped(FILES);
    listed(root, [["test/cli/main.test.ts", ""]]);
    const plan = await planJson(root);
    expect(plan.warmup).toMatchObject({
      source: "store",
      testFiles: 1,
      unlistedContainerFiles: 3,
      unlistedContainers: ["api", "workers"],
    });
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toMatch(
      /\nWarm-up: runs all 1 test files, [^\n]*; plus 3 test files in unlisted container targets \(api, workers\)\n/,
    );
  });

  it("names one target and leaves out the files the store lists", async () => {
    const root = squealShaped(FILES);
    listed(root, [
      ["test/cli/main.test.ts", ""],
      ["api/test_c.py", "api"],
    ]);
    const plan = await planJson(root);
    expect(plan.warmup).toMatchObject({
      testFiles: 2,
      unlistedContainerFiles: 2,
      unlistedContainers: ["workers"],
    });
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).toContain("; plus 2 test files in unlisted container target (workers)\n");
  });

  it("adds nothing once the store lists every container file", async () => {
    const root = squealShaped(FILES);
    listed(root, [
      ["workers/tests/test_a.py", "workers"],
      ["workers/tests/test_b.py", "workers"],
      ["api/test_c.py", "api"],
    ]);
    const plan = await planJson(root);
    expect(plan.warmup.source).toBe("store");
    expect(plan.warmup).not.toHaveProperty("unlistedContainerFiles");
    expect(plan.warmup).not.toHaveProperty("unlistedContainers");
    const { io, out } = capture(root);
    expect(await main(["setup", "--plan"], io)).toBe(0);
    expect(out.stdout).not.toContain("unlisted container");
  });
});

const JEST_ENV = { PATH: process.env.PATH ?? "", HOME: process.env.HOME ?? "" };
const JEST_TEST = 'test("adds", () => expect(1 + 1).toBe(2));\n';

/** A git repository of `files` with the installed Jest 30 linked in. */
function jestRepo(files: Readonly<Record<string, string>>): AbsolutePath {
  const root = scratch("squeal-setup-jest-paths-") as AbsolutePath;
  initRepo(root, { "CLAUDE.md": "# Agents\n", ...files });
  mkdirSync(join(root, "node_modules"), { recursive: true });
  const installed = realpathSync(join(installJest(30), "node_modules/jest"));
  symlinkSync(installed, join(root, "node_modules/jest"));
  return root;
}

describe("Jest paths counted once (review Wave 41 B1)", { timeout: 60_000 }, () => {
  /** One physical test file that two inline Jest projects, and node:test projects, select. */
  const SHARED = {
    "package.json": json({ name: "app", private: true }),
    "jest.config.cjs": `module.exports = { projects: [
  { displayName: "one", testEnvironment: "node", testMatch: ["<rootDir>/shared.test.js"] },
  { displayName: "two", testEnvironment: "node", testMatch: ["<rootDir>/shared.test.js"] },
] };
`,
    // The plan selects it by its path and runs nothing, so a Jest body serves every project.
    "shared.test.js": JEST_TEST,
  };
  const JEST = [
    { name: "one", config: "jest.config.cjs", project: "one" },
    { name: "two", config: "jest.config.cjs", project: "two" },
  ];

  it("counts one path for two Jest and two node:test projects of one file", async () => {
    const policy = {
      jest: JEST,
      nodeTest: [
        { name: "node-one", include: ["shared.test.js"] },
        { name: "node-two", include: ["shared.test.js"] },
      ],
      pytest: [],
    };
    const root = jestRepo({ ...SHARED, "squeal.config.json": json(policy) });
    const plan = await buildPlan(root, { env: JEST_ENV });
    expect(plan.runners.jest?.map((p) => [p.name, p.testFiles])).toEqual([
      ["one", 1],
      ["two", 1],
    ]);
    expect(plan.warmup).toEqual({
      source: "default",
      testFiles: 4,
      paths: 1,
      withoutCurrentResult: 4,
    });
  });

  it.each([
    ["declared", { jest: JEST, nodeTest: [], pytest: [] }, "config"],
    ["seeded", { nodeTest: [], pytest: [] }, "seed"],
  ])("counts one path for two %s Jest projects of one file", async (_, policy, source) => {
    const root = jestRepo({ ...SHARED, "squeal.config.json": json(policy) });
    const plan = await buildPlan(root, { env: JEST_ENV });
    expect(plan.runners.jest?.map((p) => [p.name, p.source, p.testFiles])).toEqual([
      ["one", source, 1],
      ["two", source, 1],
    ]);
    expect(plan.warmup).toMatchObject({ testFiles: 2, paths: 1, withoutCurrentResult: 2 });
    expect(JSON.stringify(plan.runners)).not.toContain("shared.test.js");
  });

  it("passes --check for a slow and an inputs glob that select only a Jest test file", async () => {
    const glob = "checks/*.check.js";
    const policy = {
      jest: [{ name: "checks", config: "jest.config.js" }],
      nodeTest: [],
      pytest: [],
      slow: { include: [glob] },
      inputs: { [glob]: ["src/**"] },
    };
    const files = {
      "package.json": json({ name: "app", private: true }),
      "jest.config.js":
        'module.exports = { testEnvironment: "node", testMatch: ["<rootDir>/checks/*.check.js"] };\n',
      "checks/a.check.js": JEST_TEST,
      "squeal.config.json": json(policy),
    };
    const root = jestRepo(files);
    const plan = await buildPlan(root, { env: JEST_ENV });
    expect(plan.runners.jest?.map((p) => [p.name, p.testFiles])).toEqual([["checks", 1]]);
    expect(plan.config.problems).toEqual([]);
    expect(plan.outdated).toEqual([]);
    const { io, out } = capture(root, { ...harnessEnv(["claude"]), ...JEST_ENV });
    expect(await main(["setup", "--check"], io)).toBe(0);
    expect(out.stdout).toContain("Nothing is outdated.");
  });
});
