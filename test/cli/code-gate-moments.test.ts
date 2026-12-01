import { existsSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { git } from "../hash/git-repo.js";
import { edit, KEPT_ONE, noEstimate, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import {
  DOUBLED,
  failingSetupAdapters,
  NODE_BASE,
  overrunningAdapters,
  runMoments,
  writeUnusablePart,
} from "./code-gate-moments-kit.js";

/*
 * Spec 020 (row 020-69, card 4): ordered moment pins for `squeal code --base`.
 * Each case records adapter calls, stderr lines, stdout lines, keep completion
 * and command return into one shared log and asserts the whole log as literals.
 */

const BASE_ENV_KEY = "GATE_BASE_MOMENTS_VAR";
const savedBaseEnv = process.env[BASE_ENV_KEY];

afterEach(() => {
  vi.useRealTimers();
  if (savedBaseEnv === undefined) delete process.env[BASE_ENV_KEY];
  else process.env[BASE_ENV_KEY] = savedBaseEnv;
});

/** As the 0.1.694 driver read them (taken from a run of this pin on it). */
const INJECTED_READS = (base: string): string[] => [
  "io.cwd",
  `stderr: squeal code: squeal.config.json at ${base}: "complexity.threshold" must be a positive integer, got -1`,
  // The stores' environment, then the rerun command's own read, once the durations store is open.
  "io.env",
  "io.env",
  "env CODEX_SESSION_ID",
  // The test seams, last of the collector's options.
  "io.hostLoad",
  "io.hostLoad",
  "io.chunkFiles",
  "open node:test:unit",
  "close node:test:unit",
  // The report: its time, then the command of its `--json` line.
  "io.now",
  "io.env",
  "env CODEX_SESSION_ID",
  `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
  "stdout: JSON report: squeal code --base main --json",
  // After the verdict: the command of the stored-failures line.
  "io.env",
  "env CODEX_SESSION_ID",
];
const REFUSED_READS: string[] = ["io.cwd"];

const TWO_FILES: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "src/fail.mjs": "export function wrong(x) {\n  return x * 2;\n}\n",
  "test/fail.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { wrong } from "../src/fail.mjs";\n\ntest("wrong", () => assert.equal(wrong(2), 5));\n',
};

const PREPARE_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [
      {
        name: "unit",
        include: ["test/*.test.mjs"],
        prepare: { command: [process.execPath, "-e", "console.log('prepared-ok')"] },
      },
    ],
  })}\n`,
};

const POLICY_PROBLEM_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
    complexity: { threshold: -1 },
  })}\n`,
};

const COVERAGE_OFF_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
    coverage: { enabled: false },
  })}\n`,
};

describe("squeal code --base: ordered moments (row 020-69)", () => {
  it("a plain run", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });
    process.env[BASE_ENV_KEY] = "outer";

    const ran = await runMoments(root, ["--base", "main"], {
      env: { [BASE_ENV_KEY]: "io-only" },
      tag: () => `env=${process.env[BASE_ENV_KEY] ?? "<unset>"}`,
    });

    expect(ran.code).toBe(0);
    expect(process.env[BASE_ENV_KEY]).toBe("outer");
    expect(ran.log).toEqual([
      "open node:test:unit env=outer",
      "stderr: squeal code: node:test: 1 test file to run (tests 1)",
      `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
      "run test/math.test.mjs env=outer",
      "run-end test/math.test.mjs env=outer",
      "close node:test:unit env=outer",
      `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
      "stdout: JSON report: squeal code --base main --json",
      `stderr: ${KEPT_ONE.trimEnd()}`,
      "keep-last-line",
      "return 0",
    ]);
  });

  it("coverage off: prints no stored-results line (row 020-78)", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(COVERAGE_OFF_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main"]);

    expect(ran.code).toBe(0);
    expect(
      ran.log.filter(
        (line) => line.startsWith("stderr:") && line.includes("stored results were not read"),
      ),
    ).toEqual([]);
    expect(ran.log).toEqual([
      "open node:test:unit",
      "stderr: squeal code: node:test: 1 test file to run (tests 1)",
      `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
      "run test/math.test.mjs",
      "run-end test/math.test.mjs",
      "close node:test:unit",
      `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
      "stdout: JSON report: squeal code --base main --json",
      "return 0",
    ]);
  });

  it(
    "parts with an unusable part: unusable-part note prints before adapters open",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(NODE_BASE);
      const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
      const partsDir = join(root, ".parts");
      const partFile = writeUnusablePart(partsDir);
      edit(root, { "src/math.mjs": DOUBLED });

      const ran = await runMoments(root, ["--base", "main", "--parts", partsDir]);

      expect(ran.code).toBe(0);
      expect(ran.log).toEqual([
        `stderr: squeal code: 1 part gives no evidence, so its test files run: squeal-ci-part/3 holds no coverage record (${partFile})`,
        "open node:test:unit",
        "stderr: squeal code: node:test: 1 test file to run (tests 1)",
        `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
        "run test/math.test.mjs",
        "run-end test/math.test.mjs",
        "close node:test:unit",
        `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
        `stdout: JSON report: squeal code --base main --parts ${partsDir} --json`,
        `stderr: ${KEPT_ONE.trimEnd()}`,
        "keep-last-line",
        "return 0",
      ]);
    },
  );

  it(
    "a stores hit: read count after close, nothing runs for the stored file, after-verdict before keep",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(TWO_FILES);
      const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
      edit(root, { "src/fail.mjs": "export function wrong(x) {\n  return x + x;\n}\n" });
      await runMoments(root, ["--base", "main"]);
      edit(root, { "src/math.mjs": DOUBLED });

      const ran = await runMoments(root, ["--base", "main"]);

      expect(ran.code).toBe(3);
      expect(ran.log).toEqual([
        "open node:test:unit",
        "stderr: squeal code: node:test: 2 test files selected (tests 2): 1 to run, 1 read from the stores",
        `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
        "run test/math.test.mjs",
        "run-end test/math.test.mjs",
        "close node:test:unit",
        "stderr: squeal code: 1 of 2 selected test files read from the stores",
        `stdout: Code gate: incomplete. 2 changed functions against main (merge base ${base}): 2 incomplete.`,
        "stdout:   src/fail.mjs:1  wrong  CC 1, coverage 100%, CRAP 1: incomplete: a selected test failed",
        "stdout:   src/math.mjs:1  double  CC 1, coverage 100%, CRAP 1: incomplete: a selected test failed outside its loaders: test/fail.test.mjs › wrong",
        "stdout:   test/fail.test.mjs: failed: wrong",
        "stdout: JSON report: squeal code --base main --json",
        "stderr: squeal code: 1 failed test file was read from the stores and did not run here (test/fail.test.mjs). To run it once more: squeal code --base main --rerun-stored-failures",
        `stderr: ${KEPT_ONE.trimEnd()}`,
        "keep-last-line",
        "return 3",
      ]);
    },
  );

  it(
    "a prepare: announcement and output after estimate and before its run (rule 5)",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(PREPARE_BASE);
      const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
      edit(root, { "src/math.mjs": DOUBLED });

      const ran = await runMoments(root, ["--base", "main"]);

      expect(ran.code).toBe(0);
      expect(ran.log).toEqual([
        "open node:test:unit",
        "stderr: squeal code: node:test: 1 test file to run (tests 1)",
        `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
        `stderr: squeal code: node:test entry "unit": prepare: ${process.execPath} -e console.log('prepared-ok')`,
        "stderr: prepared-ok",
        "run test/math.test.mjs",
        "run-end test/math.test.mjs",
        "close node:test:unit",
        `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
        "stdout: JSON report: squeal code --base main --json",
        "return 0",
      ]);
    },
  );

  it("an overrun: overrun line prints between the run's start and end", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main", "--timeout", "20"], {
      adapters: overrunningAdapters(),
    });

    expect(ran.code).toBe(0);
    expect(ran.log).toEqual([
      "open node:test:unit",
      "stderr: squeal code: node:test: 1 test file to run (tests 1)",
      `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
      "run test/math.test.mjs",
      "stderr: squeal code: node:test is still running test/math.test.mjs after 10 s (no stored duration); 10 s of the 20 s budget used",
      "run-end test/math.test.mjs",
      "close node:test:unit",
      `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
      "stdout: JSON report: squeal code --base main --timeout 20 --json",
      `stderr: ${KEPT_ONE.trimEnd()}`,
      "keep-last-line",
      "return 0",
    ]);
  });

  it("a base policy problem: prints as the first line before adapters open", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(POLICY_PROBLEM_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main"]);

    expect(ran.code).toBe(0);
    expect(ran.log).toEqual([
      `stderr: squeal code: squeal.config.json at ${base}: "complexity.threshold" must be a positive integer, got -1`,
      'stderr: squeal code: squeal.config.json: "complexity.threshold" must be a positive integer, got -1',
      "open node:test:unit",
      "stderr: squeal code: node:test: 1 test file to run (tests 1)",
      `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
      "run test/math.test.mjs",
      "run-end test/math.test.mjs",
      "close node:test:unit",
      `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
      "stdout: JSON report: squeal code --base main --json",
      `stderr: ${KEPT_ONE.trimEnd()}`,
      "keep-last-line",
      "return 0",
    ]);
  });

  // Review 0.1.696 B1 and its residual: every read of a value the caller injects (`io.cwd`,
  // `io.env`, `io.hostLoad`, `io.chunkFiles`, `io.now`) and of the session marker in the
  // environment, in order, among the lines and adapter calls around them.
  it("the injected values: each read at its moment, in one log", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(POLICY_PROBLEM_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main"], {
      envReads: ["CODEX_SESSION_ID"],
      ioReads: true,
    });

    expect(ran.code).toBe(0);
    const injected = (line: string) => line.startsWith("io.") || line.startsWith("env ");
    const marks = (line: string) =>
      injected(line) ||
      line.includes(` at ${base}: `) ||
      line.startsWith("open ") ||
      line.startsWith("close ") ||
      line.startsWith("stdout: ");
    expect(ran.log.filter(marks)).toEqual(INJECTED_READS(base));
  });

  it("a scope usage error: takes the working directory and nothing else", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    edit(root, { "src/math.mjs": DOUBLED });

    const refused = await runMoments(root, ["--base", "main", "--group", "no-such-group"], {
      envReads: ["CODEX_SESSION_ID"],
      ioReads: true,
    });

    expect(refused.code).toBe(2);
    // The refusal comes before the stores: no environment, seam or clock is taken.
    expect(refused.log.filter((line) => line.startsWith("io.") || line.startsWith("env "))).toEqual(
      REFUSED_READS,
    );
  });

  it("a scope usage error: exits 2 before any store or adapter is touched", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main", "--group", "nonexistent"]);

    expect(ran.code).toBe(2);
    expect(existsSync(join(root, ".git", "squeal"))).toBe(false);
    expect(ran.log).toEqual([
      "stderr: squeal code: --group nonexistent: no test group of that name at the merge base; its test groups are tests, slow",
      "stderr: Usage: squeal code --base <ref> [<path>...] [--test <file>...] [--group <name>...] [--parts <dir|file>...] [--timeout <seconds>] [--exceptions <file>] [--narrow] [--rerun-stored-failures] [--json]",
      "return 2",
    ]);
  });

  it("a collector setup error: prints after the adapters' notes with no report", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main"], {
      adapters: failingSetupAdapters("adapter setup note", "runner failed to start"),
    });

    expect(ran.code).toBe(2);
    expect(ran.log).toEqual([
      "open node:test:unit",
      "stderr: squeal code: adapter setup note",
      "stderr: squeal code: runner failed to start",
      "return 2",
    ]);
  });
});
