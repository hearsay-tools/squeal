import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { checksText } from "../../src/cli/checks-text.js";
import { type CliIo, main } from "../../src/cli/main.js";
import { loadPolicy, readPolicy } from "../../src/core/daemon/policy.js";
import { groupView } from "../../src/core/scheduler/slow.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { RUNNER_KINDS } from "../../src/core/types/runner-kinds.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR, CODEX_SKILL } from "../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR, PI_SKILL } from "../../src/harness/pi/build.js";
import { appendRevisions, check, fakeRepo, seedStore, state } from "../status/helpers.js";
import { tempDir } from "../store/helpers.js";

vi.mock("../../src/core/daemon/policy.js", { spy: true });

/*
 * Row 005-126: `squeal checks` lists the checks of squeal.config.json in
 * config order, then the default ones, one fact per line, with the last
 * result where a store has one. It needs no daemon and writes nothing.
 */

const CHECKS = [
  { name: "unit", runner: "vitest", tests: ["test/unit/**"], at: "edit" },
  { name: "api", runner: "vitest", tests: ["test/api/**"], at: "pause" },
  {
    name: "browser",
    runner: "vitest",
    tests: ["test/browser/**"],
    at: "manual",
    description: "Browser tests; slow, they need Chrome.",
  },
  { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "manual" },
];

/** A repository with `config` as squeal.config.json; with `files`, a store listing them. */
function repo(
  config: object,
  files: readonly [string, "pass" | "fail" | "stale", project?: string][] = [],
) {
  const r = fakeRepo();
  writeFileSync(join(r.main, "squeal.config.json"), JSON.stringify(config));
  if (files.length > 0) {
    const store = seedStore(r);
    const id = r.mainId;
    const root = { id, root: r.main, commonDir: r.commonDir, isMain: true, registeredAt: 1 };
    store.worktrees.upsert({ ...root, daemon: null });
    appendRevisions(store, id, 4, { head: null, dirty: false });
    for (const [path, outcome, project = ""] of files) {
      const testFile = { project: project as never, path: path as never };
      const key = `key-${path}` as CheckKey;
      const row = { worktreeId: id, testFile, key, revision: 4 as RevisionNumber, pending: null };
      store.testFileKeys.upsertMany([row]);
      const validity = outcome === "stale" ? "stale" : "current";
      const result = outcome === "stale" ? "pass" : outcome;
      store.knownStates.upsertMany([
        state(id, check(path, "works"), { outcome: result, validity, observedAt: 4 }),
      ]);
    }
    store.close();
  }
  return r.main;
}

/** Every shipped copy of the squeal skill. */
const SKILL_COPIES = [
  join(PLUGIN_DIR, "skills", "squeal"),
  join(CODEX_RUNTIME_DIR, CODEX_SKILL),
  join(PI_PLUGIN_DIR, PI_SKILL),
];

function run(cwd: string, args: readonly string[] = [], env: NodeJS.ProcessEnv = {}) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    cwd,
    env,
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
  };
  const code = main(["checks", ...args], io);
  return { code, stdout, stderr };
}

describe("squeal checks (row 005-126)", () => {
  it("lists an edit, a between-turns and two manual checks, one described, with no store", () => {
    const { code, stdout, stderr } = run(repo({ checks: CHECKS }));
    expect({ code, stderr }).toEqual({ code: 0, stderr: "" });
    expect(stdout).toBe(
      [
        "The checks Squeal runs in this repository (squeal.config.json):",
        "",
        "unit",
        "  Selects: Vitest test files matching test/unit/**",
        "  Runs: after each edit",
        "  Run it now: `squeal run unit --wait 60000`",
        "",
        "api",
        "  Selects: Vitest test files matching test/api/**",
        "  Runs: between your turns: Squeal starts it when your turn ends, not after an edit",
        "  Run it now: `squeal run api --wait 60000`",
        "",
        "browser",
        "  Description: Browser tests; slow, they need Chrome.",
        "  Selects: Vitest test files matching test/browser/**",
        "  Runs: only on request: Squeal does not start it; `squeal run browser --wait 60000` does",
        "  Run it now: `squeal run browser --wait 60000`",
        "  Before a pull request: `squeal run browser --base <ref> --wait` runs only the test files your changes since <ref> select; the check's other files wait for `squeal run browser` or CI",
        "",
        "e2e",
        "  Selects: Vitest test files matching test/e2e/**",
        "  Runs: only on request: Squeal does not start it; `squeal run e2e --wait 60000` does",
        "  Run it now: `squeal run e2e --wait 60000`",
        "  Before a pull request: `squeal run e2e --base <ref> --wait` runs only the test files your changes since <ref> select; the check's other files wait for `squeal run e2e` or CI",
        "",
        "tests",
        "  Selects: the test files no other check selects",
        "  Runs: after each edit",
        "  Run it now: `squeal run tests --wait 60000`",
        "",
        "Squeal does not cover typecheck, build or any other test suite: run those yourself.",
        "",
      ].join("\n"),
    );
  });

  it("adds each check's files and last result from the store, and leaves out an empty tests check", () => {
    const root = repo({ checks: CHECKS }, [
      ["test/unit/a.test.ts", "pass"],
      ["test/unit/b.test.ts", "fail"],
      ["test/api/a.test.ts", "stale"],
      ["test/e2e/a.test.ts", "pass"],
    ]);
    const { stdout } = run(root);
    expect(stdout).toContain(
      [
        "unit",
        "  Selects: Vitest test files matching test/unit/**",
        "  Test files now: 2",
        "  Runs: after each edit",
        "  Run it now: `squeal run unit --wait 60000`",
        "  Last result at revision 4: 1 pass, 1 fails",
        "",
        "api",
        "  Selects: Vitest test files matching test/api/**",
        "  Test files now: 1",
        "  Runs: between your turns: Squeal starts it when your turn ends, not after an edit",
        "  Run it now: `squeal run api --wait 60000`",
        "  Last result at revision 4: 1 not current",
        "",
        "browser",
        "  Description: Browser tests; slow, they need Chrome.",
        "  Selects: Vitest test files matching test/browser/**",
        "  Test files now: 0",
      ].join("\n"),
    );
    expect(stdout).toContain("e2e\n");
    expect(stdout).toContain("  Last result at revision 4: 1 pass\n");
    // No test file is left that no check selects.
    expect(stdout).not.toContain("tests\n");
  });

  it("prints the default checks of a config with no checks key, without claiming the key is absent (row 005-164)", () => {
    const root = repo({ lint: { enabled: true } }, [["test/a.test.ts", "pass"]]);
    const { code, stdout } = run(root);
    expect(code).toBe(0);
    expect(stdout).toBe(
      [
        "squeal.config.json declares no checks; these are the default checks.",
        "",
        "tests",
        "  Selects: the test files no other check selects",
        "  Test files now: 1",
        "  Runs: after each edit",
        "  Run it now: `squeal run tests --wait 60000`",
        "  Last result at revision 4: 1 pass",
        "",
        "lint",
        "  Selects: lint with eslint and oxlint",
        "  Runs: after each edit, on the edited file",
        "  Run it now: `squeal run lint --wait 60000`",
        "  Findings: `squeal lint`",
        "",
        "Squeal does not cover typecheck, build or any other test suite: run those yourself.",
        "",
      ].join("\n"),
    );
  });

  it("names the slow check where the config marks files slow, and Stop's wait", () => {
    const root = repo({ slow: { include: ["test/slow/**"] }, stop: { requireSlowSuite: true } });
    const { stdout } = run(root);
    expect(stdout).toContain(
      [
        "slow",
        "  Selects: test files marked slow: slow.include test/slow/**",
        "  Runs: after each edit; Stop waits for it",
        "  Starts after: tests",
        "  Run it now: `squeal run slow --wait 60000`",
      ].join("\n"),
    );
    expect(stdout).toContain(
      "  Selects: the test files no other check selects, except those marked slow\n",
    );
  });

  it("prints the block the skill's commands.md shows, in every copy (row 005-128)", () => {
    const contract = {
      name: "contract",
      runner: "vitest",
      tests: ["test/contract/**"],
      at: "manual",
      description: "The invoice JSON against the billing API's schema.",
    };
    const { stdout } = run(repo({ checks: [contract] }, [["test/contract/a.test.ts", "pass"]]));
    const block = stdout.slice(
      stdout.indexOf("contract\n"),
      stdout.indexOf("\n\n", stdout.indexOf("contract\n")),
    );
    expect(block.split("\n")).toHaveLength(8);
    for (const dir of SKILL_COPIES) {
      const commands = readFileSync(join(dir, "references", "commands.md"), "utf8");
      expect(commands).toContain(`\`\`\`text\n${block}\n\`\`\``);
    }
  });

  // Review of cand/0.1.565: lint tools no lint check owns keep lint's own moment (019 D2), and
  // `squeal checks` lists them (D6), as the lint pass reads ownership (`lintGroupOf`).
  describe("the default lint check beside lint checks", () => {
    const LINT_BLOCK = (tools: string) =>
      [
        "lint",
        `  Selects: lint with ${tools}`,
        "  Runs: after each edit, on the edited file",
        "  Run it now: `squeal run lint --wait 60000`",
        "  Findings: `squeal lint`",
      ].join("\n");

    it("lists the tools no lint check owns, after each edit", () => {
      const config = {
        lint: { enabled: true, tools: ["eslint", "oxlint"] },
        checks: [{ name: "style", lint: ["eslint"], at: "manual" }],
      };
      const { stdout } = run(repo(config));
      expect(stdout).toContain(
        "style\n  Selects: lint with eslint\n  Runs: only on request: Squeal does not start it;",
      );
      expect(stdout).toContain(`\n${LINT_BLOCK("oxlint")}\n`);
    });

    // Row 017-40: a declared check named lint keeps the name, so the default one has no run command.
    it("gives the default lint check no run command when a declared check is named lint", () => {
      const config = {
        lint: { enabled: true, tools: ["eslint", "oxlint"] },
        checks: [{ name: "lint", lint: ["eslint"], at: "manual" }],
      };
      const { stdout } = run(repo(config));
      expect(stdout).toContain("  Run it now: `squeal run lint --wait 60000`");
      expect(stdout).toContain(
        "\nlint\n  Selects: lint with oxlint\n  Runs: after each edit, on the edited file\n  Findings: `squeal lint`\n",
      );
    });

    it("lists no default lint check when lint checks own every tool", () => {
      const config = {
        lint: { enabled: true, tools: ["eslint", "oxlint"] },
        checks: [
          { name: "style", lint: ["eslint"], at: "manual" },
          { name: "fast", lint: ["oxlint"], at: "commit" },
        ],
      };
      expect(run(repo(config)).stdout).not.toContain("\nlint\n");
      const all = { lint: { enabled: true }, checks: [{ name: "style", lint: true, at: "pause" }] };
      expect(run(repo(all)).stdout).not.toContain("\nlint\n");
    });

    it("lists every tool with no lint check, and no lint with lint off", () => {
      const tests = [{ name: "unit", runner: "vitest", tests: ["test/**"], at: "edit" }];
      const on = { lint: { enabled: true, tools: ["eslint", "oxlint"] }, checks: tests };
      expect(run(repo(on)).stdout).toContain(`\n${LINT_BLOCK("eslint and oxlint")}\n`);
      const off = { lint: { enabled: false }, checks: tests };
      expect(run(repo(off)).stdout).not.toContain("lint");
    });

    // Review of cand/0.1.565, B1's second config: lint is off by default, so the pass lints
    // nothing, and a declared lint check says so instead of claiming it runs.
    it("says a lint check never runs while lint is off, and gives no run command", () => {
      const config = { checks: [{ name: "style", lint: ["eslint"], at: "edit" }] };
      const { stdout } = run(repo(config));
      expect(stdout).toContain(
        [
          "style",
          "  Selects: lint with eslint",
          "  Runs: never: lint is off (lint.enabled in squeal.config.json)",
          "",
        ].join("\n"),
      );
      expect(stdout).not.toContain("squeal run style");
      expect(stdout).not.toContain("\nlint\n");
    });

    it("says a lint check never runs when checks above it own each of its tools", () => {
      const config = {
        lint: { enabled: true, tools: ["eslint", "oxlint"] },
        checks: [
          { name: "all", lint: true, at: "commit" },
          { name: "fast", lint: ["oxlint"], at: "manual" },
        ],
      };
      const { stdout } = run(repo(config));
      expect(stdout).toContain("all\n  Selects: lint with eslint and oxlint\n");
      expect(stdout).toContain(
        "fast\n  Selects: lint with oxlint\n  Runs: never: a check above it owns each of its tools\n",
      );
      expect(stdout).not.toContain("squeal run fast");
    });

    // Review 0.1.565-r2 N1 (row 005-130): with no tools there is no check above it to name.
    it("says a lint check never runs when lint.tools is empty", () => {
      const config = {
        lint: { enabled: true, tools: [] },
        checks: [{ name: "style", lint: true, at: "edit" }],
      };
      const { stdout } = run(repo(config));
      expect(stdout).toContain(
        "style\n  Selects: lint, every tool in lint.tools\n  Runs: never: lint.tools is empty (squeal.config.json)\n",
      );
      expect(stdout).not.toContain("squeal run style");
    });
  });

  it("refuses an argument", () => {
    const { code, stderr } = run(repo({}), ["--json"]);
    expect(code).toBe(2);
    expect(stderr).toBe('squeal checks: unknown argument "--json"\nUsage: squeal checks\n');
  });

  it("says who starts a check at Stop and one at commit", () => {
    const checks = [
      { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
      { name: "style", lint: true, at: "commit", description: "ESLint." },
    ];
    const { stdout } = run(repo({ lint: { enabled: true }, checks }));
    expect(stdout).toContain(
      "  Runs: at Stop: Squeal starts it when you stop, and Stop waits for it, not after an edit\n",
    );
    expect(stdout).toContain(
      [
        "style",
        "  Description: ESLint.",
        "  Selects: lint with eslint and oxlint",
        "  Runs: when you commit: Squeal starts it when it sees a new commit, not after an edit",
        "  Run it now: `squeal run style --wait 60000`",
      ].join("\n"),
    );
  });

  it("ends with what Squeal does not run, as the primer says it", () => {
    const root = repo({ vitest: { exclude: ["test/e2e/**"] } });
    writeFileSync(join(root, "package.json"), '{"type":"module"}\n');
    writeFileSync(join(root, "vitest.config.ts"), "export default {};\n");
    const { stdout } = run(root);
    expect(stdout).toMatch(
      /\n\nSqueal does not cover typecheck, build, the Vitest test files matching "test\/e2e\/\*\*", which squeal.config.json excludes, or any other test suite: run those yourself.\n$/,
    );
  });

  // Spec 020 D21 (row 020-78): when coverage or complexity is off in the worktree's policy,
  // `squeal checks` prints one paragraph after the last block and before "Squeal does not cover".
  describe("the quality gate coverage-off paragraph (row 020-78)", () => {
    const NOT_COVERED =
      "Squeal does not cover typecheck, build or any other test suite: run those yourself.";
    const BASE_DEFAULT_LINES = [
      "squeal.config.json declares no checks; these are the default checks.",
      "",
      "tests",
      "  Selects: the test files no other check selects",
      "  Runs: after each edit",
      "  Run it now: `squeal run tests --wait 60000`",
    ];
    const COVERAGE_OFF_PARAGRAPH =
      "Quality gate (`squeal code --base <ref>`): coverage is off (coverage.enabled in squeal.config.json), so the gate reads no stored results and runs every test file it selects on the machine it is started on.";
    const COMPLEXITY_OFF_PARAGRAPH =
      "Quality gate (`squeal code --base <ref>`): complexity is off (complexity.enabled in squeal.config.json), so the gate reads no stored results and runs every test file it selects on the machine it is started on.";

    it("prints the coverage-off paragraph once, after the last block and before the last paragraph", () => {
      const { code, stdout, stderr } = run(repo({ coverage: { enabled: false } }));
      expect({ code, stderr }).toEqual({ code: 0, stderr: "" });
      expect(stdout).toBe(
        [...BASE_DEFAULT_LINES, "", COVERAGE_OFF_PARAGRAPH, "", NOT_COVERED, ""].join("\n"),
      );
      expect(stdout.split(COVERAGE_OFF_PARAGRAPH)).toHaveLength(2);
      expect(stdout.endsWith(`\n\n${NOT_COVERED}\n`)).toBe(true);
    });

    it("uses the coverage wording when both coverage and complexity are off", () => {
      const { code, stdout } = run(
        repo({ coverage: { enabled: false }, complexity: { enabled: false } }),
      );
      expect(code).toBe(0);
      expect(stdout).toBe(
        [...BASE_DEFAULT_LINES, "", COVERAGE_OFF_PARAGRAPH, "", NOT_COVERED, ""].join("\n"),
      );
    });

    it("names complexity when complexity is off and coverage is on", () => {
      const { code, stdout } = run(
        repo({ coverage: { enabled: true }, complexity: { enabled: false } }),
      );
      expect(code).toBe(0);
      expect(stdout).toBe(
        [...BASE_DEFAULT_LINES, "", COMPLEXITY_OFF_PARAGRAPH, "", NOT_COVERED, ""].join("\n"),
      );
      expect(stdout.endsWith(`\n\n${NOT_COVERED}\n`)).toBe(true);
    });

    it("prints no paragraph when both are on, matching the base output byte for byte", () => {
      const expected = [...BASE_DEFAULT_LINES, "", NOT_COVERED, ""].join("\n");
      const explicit = run(repo({ coverage: { enabled: true }, complexity: { enabled: true } }));
      const implicit = run(repo({}));
      expect(explicit.code).toBe(0);
      expect(explicit.stdout).toBe(expected);
      expect(implicit.stdout).toBe(expected);
      expect(explicit.stdout).not.toContain("Quality gate");
    });

    it("puts the received command name in the paragraph's backticks", () => {
      const policy = readPolicy(repo({ coverage: { enabled: false } }));
      const text = checksText(
        policy,
        groupView(policy).groups,
        null,
        "/opt/squeal/bin/squeal",
        NOT_COVERED,
      );
      expect(text).toContain(
        "\n\nQuality gate (`/opt/squeal/bin/squeal code --base <ref>`): coverage is off (coverage.enabled in squeal.config.json), so the gate reads no stored results and runs every test file it selects on the machine it is started on.\n\n",
      );
    });

    it("reads the policy once with the paragraph and once without", () => {
      const spy = vi.mocked(loadPolicy);
      const offRoot = repo({ coverage: { enabled: false } });
      const onRoot = repo({ coverage: { enabled: true }, complexity: { enabled: true } });

      spy.mockClear();
      const off = run(offRoot);
      expect(off.code).toBe(0);
      expect(off.stdout).toContain(COVERAGE_OFF_PARAGRAPH);
      expect(spy).toHaveBeenCalledTimes(1);

      spy.mockClear();
      const on = run(onRoot);
      expect(on.code).toBe(0);
      expect(on.stdout).not.toContain("Quality gate");
      expect(spy).toHaveBeenCalledTimes(1);
    });
  });

  // Row 005-153: `squeal checks` names only the lint tools the worktree installed once one is,
  // and the tools it lacks; with none installed (no node_modules), the configured tools as before.
  describe("installed lint tools (row 005-153)", () => {
    function install(root: string, tool: string): void {
      mkdirSync(join(root, "node_modules", tool), { recursive: true });
      writeFileSync(join(root, "node_modules", tool, "package.json"), "{}");
    }

    it("lists the installed tool and names the one not installed, in the default lint block", () => {
      const root = repo({ lint: { enabled: true, tools: ["eslint", "oxlint"] } });
      install(root, "eslint");
      const { stdout } = run(root);
      expect(stdout).toContain("\nlint\n  Selects: lint with eslint (oxlint not installed)\n");
      expect(stdout).not.toContain("eslint and oxlint");
    });

    it("lists the installed tool and names the one not installed, in a lint check", () => {
      const root = repo({
        lint: { enabled: true, tools: ["eslint", "oxlint"] },
        checks: [{ name: "style", lint: true, at: "commit" }],
      });
      install(root, "oxlint");
      expect(run(root).stdout).toContain(
        "style\n  Selects: lint with oxlint (eslint not installed)\n",
      );
    });

    it("keeps every configured tool when all or none are installed", () => {
      const config = { lint: { enabled: true, tools: ["eslint", "oxlint"] } };
      const none = repo(config);
      expect(run(none).stdout).toContain("  Selects: lint with eslint and oxlint\n");
      const both = repo(config);
      install(both, "eslint");
      install(both, "oxlint");
      expect(run(both).stdout).toContain("  Selects: lint with eslint and oxlint\n");
    });
  });

  // Row 005-153: with declared container targets, `squeal checks` says which this machine has
  // not allowed, so it never reads as ready while their projects cannot run.
  describe("container readiness (row 005-153)", () => {
    const CONTAINERS = {
      containers: { backend: { image: "saas/backend" }, workers: { image: "saas/workers" } },
    };

    function consent(root: string, allow: object | null) {
      const xdg = tempDir("squeal-xdg-");
      if (allow !== null) {
        mkdirSync(join(xdg, "squeal"), { recursive: true });
        const file = join(xdg, "squeal", "containers.json");
        writeFileSync(file, JSON.stringify({ allow: { [root]: allow } }));
      }
      return { env: { XDG_CONFIG_HOME: xdg }, path: join(xdg, "squeal", "containers.json") };
    }

    it("names every target this machine has not allowed", () => {
      const root = repo(CONTAINERS);
      const { env, path } = consent(root, null);
      const { code, stdout } = run(root, [], env);
      expect(code).toBe(0);
      expect(stdout).toContain(
        `\nContainers: backend, workers not allowed in ${path}; their projects' test files stay unknown until \`squeal setup --allow-container backend --allow-container workers\` allows them and their images exist locally.\n`,
      );
    });

    it("names the allowed targets apart from the ones not allowed", () => {
      const root = repo(CONTAINERS);
      const { env, path } = consent(root, { enabled: true, targets: ["workers"] });
      const { stdout } = run(root, [], env);
      expect(stdout).toContain(
        `\nContainers: backend not allowed in ${path}; their projects' test files stay unknown until \`squeal setup --allow-container backend\` allows them and their images exist locally. workers allowed; Squeal never builds or pulls its image.\n`,
      );
    });

    it("says every target is allowed, and nothing with no containers key", () => {
      const root = repo(CONTAINERS);
      const { env } = consent(root, { enabled: true, targets: "all" });
      expect(run(root, [], env).stdout).toContain(
        "\nContainers: backend, workers allowed; Squeal never builds or pulls their images.\n",
      );
      expect(run(repo({ checks: CHECKS })).stdout).not.toContain("Containers:");
    });

    // Row 005-156: the count holds the daemon's listing only; a container project it lists no
    // file of is named beside it, so 1 file never reads as the whole check.
    const WORKERS = {
      name: "workers-py",
      cwd: "workers",
      include: ["tests/**/test_*.py"],
      container: "workers",
    };
    const BACKEND = {
      name: "backend-py",
      cwd: "api",
      include: ["test_*.py"],
      container: "backend",
    };
    const WITH_PROJECTS = { ...CONTAINERS, pytest: [BACKEND, WORKERS] };

    it("annotates the tests check's count with each unlisted container project", () => {
      const root = repo(WITH_PROJECTS, [["src/a.test.ts", "pass"]]);
      const { env } = consent(root, { enabled: true, targets: ["workers"] });
      const { stdout } = run(root, [], env);
      // backend is not allowed; workers is allowed but the store lists none of its files.
      expect(stdout).toContain(
        "  Test files now: 1 (excluding unlisted container projects: backend-py, workers-py)\n",
      );
    });

    it("annotates only the check that owns the unlisted project", () => {
      const config = {
        ...CONTAINERS,
        pytest: [WORKERS],
        checks: [{ name: "py", runner: "pytest", at: "edit" }, ...CHECKS.slice(0, 1)],
      };
      const root = repo(config, [["test/unit/a.test.ts", "pass"]]);
      const { stdout } = run(root, [], consent(root, null).env);
      expect(stdout).toContain(
        "py\n  Selects: pytest test files\n  Test files now: 0 (excluding unlisted container projects: workers-py)\n",
      );
      expect(stdout).toContain(
        "unit\n  Selects: Vitest test files matching test/unit/**\n  Test files now: 1\n",
      );
    });

    it("keeps the count bare when every container project has listed files", () => {
      // The store lists a file of project workers-py, whose target this machine allows.
      const root = repo({ ...CONTAINERS, pytest: [WORKERS] }, [
        ["src/a.test.ts", "pass"],
        ["workers/tests/test_a.py", "pass", "workers-py"],
      ]);
      const { env } = consent(root, { enabled: true, targets: "all" });
      const { stdout } = run(root, [], env);
      expect(stdout).toContain("  Test files now: 2\n");
      expect(stdout).not.toContain("excluding unlisted");
    });

    it("keeps the count bare without container projects", () => {
      const root = repo(CONTAINERS, [["src/a.test.ts", "pass"]]);
      expect(run(root, [], consent(root, null).env).stdout).toContain("  Test files now: 1\n");
    });

    // Row 005-158 (review wave 42 B2): an explicit check owns every listed file, so the default
    // tests check counts 0; it is still shown while it owns an unlisted container project.
    describe("the default tests check owning only unlisted container projects", () => {
      const UNIT = { checks: [{ name: "unit", runner: "vitest", at: "edit" }] };
      // The config key of node:test projects, from the runner table.
      const NODE_KEY = RUNNER_KINDS["node-test"].key;
      const PROJECTS = {
        pytest: { pytest: [BACKEND] },
        "node:test": {
          [NODE_KEY]: [
            { name: "backend-js", include: ["test/**/*.test.mjs"], container: "backend" },
          ],
        },
      } as const;
      const NAME = { pytest: "backend-py", "node:test": "backend-js" } as const;
      const CASES = [
        ["pytest", true],
        ["pytest", false],
        ["node:test", true],
        ["node:test", false],
      ] as const;

      it.each(CASES)("shows it for a %s project, target allowed: %s", (runner, allowed) => {
        const config = { ...CONTAINERS, ...UNIT, ...PROJECTS[runner] };
        const root = repo(config, [["src/a.test.ts", "pass"]]);
        const allow = allowed ? { enabled: true, targets: ["backend"] } : null;
        const { stdout } = run(root, [], consent(root, allow).env);
        expect(stdout).toContain("unit\n  Selects: Vitest test files\n  Test files now: 1\n");
        expect(stdout).toMatch(
          new RegExp(
            `\\ntests\\n  Selects: [^\\n]+\\n  Test files now: 0 \\(excluding unlisted container projects: ${NAME[runner]}\\)\\n`,
          ),
        );
        // Its count is 0: it has no last result.
        const block = stdout.slice(stdout.indexOf("\ntests\n"));
        expect(block.slice(0, block.indexOf("\n\n"))).not.toContain("Last result");
      });

      it("counts its project's listed files without the note once the store lists them", () => {
        const config = { ...CONTAINERS, ...UNIT, ...PROJECTS.pytest };
        const root = repo(config, [
          ["src/a.test.ts", "pass"],
          ["api/test_a.py", "pass", "backend-py"],
        ]);
        const allow = { enabled: true, targets: ["backend"] };
        const { stdout } = run(root, [], consent(root, allow).env);
        // The store lists backend-py's file under tests: shown by its count, unannotated.
        expect(stdout).toContain("\ntests\n");
        expect(stdout).not.toContain("excluding unlisted");
      });
    });
  });
});
