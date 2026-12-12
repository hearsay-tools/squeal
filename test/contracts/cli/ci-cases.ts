import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { SETTLED_VARIABLE } from "../../../src/core/ci/certify.js";
import { cloneOf, committed, scratch, VITEST } from "../../ci/fixture.js";
import { NOW } from "../../status/slow-tier-seed.js";
import type { CliCase } from "./cases.js";

/*
 * Row 018-110 (spec 018 D8, D9) for spec 032 D13: `ci export` of parts
 * `ci record` wrote, one of them withheld whole. Its stdout is the counts
 * line with the withheld files' own reason, or nothing when no file is
 * left (exit 1); the per-file lines and `ci record`'s own line go to
 * stderr, which the parity test does not compare: `../ci/` holds them.
 * The recipe records with TypeScript's CLI from source, so both sides
 * export the same parts.
 */

/** tsx's loader by URL, as `parity.ts` resolves it. */
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
const CLI = join(resolve(import.meta.dirname, "../../.."), "src/cli/index.ts");

/** The research probe's fixture (`research/probes/ci-export-uncertified/`). */
const FILES = {
  "package.json": JSON.stringify({ name: "ci-withheld", private: true, type: "module" }),
  "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"] } });\n`,
  "a.ts": "export const a = 1;\n",
  "a.test.ts": `import { expect, test } from "vitest";\nimport { a } from "./a.js";\ntest("a", () => expect(a).toBe(1));\n`,
  // A test whose child's env names another recording, as a test that runs `squeal ci record` does.
  "b.test.ts": `import { execFileSync } from "node:child_process";
import { test } from "vitest";
test("b", () => {
  execFileSync(process.execPath, ["-e", "0"], { env: { ...process.env, SQUEAL_CI_RECORD: JSON.stringify({ another: "recording" }) } });
});
`,
};

/** `squeal ci record --out <out> [--shard <shard>] -- vitest run <files>` in `root`, as CI runs it. */
function record(root: string, out: string, files: readonly string[], shard?: string): void {
  const run = spawnSync(
    process.execPath,
    [
      "--import",
      TSX,
      CLI,
      "ci",
      "record",
      "--out",
      out,
      ...(shard === undefined ? [] : ["--shard", shard]),
      "--",
      process.execPath,
      VITEST,
      "run",
      ...files,
    ],
    {
      cwd: root,
      encoding: "utf8",
      // Fixtures written just before the command: each read counts as settled (`test/ci/settled.ts`).
      env: { ...process.env, CI: "true", [SETTLED_VARIABLE]: "-Infinity" },
      timeout: 120_000,
    },
  );
  if (run.status !== 0) throw new Error(`ci record failed (${run.status}): ${run.stderr}`);
}

/**
 * A clone of the fixture with the parts in `../parts`: `a.test.ts` and
 * `b.test.ts` recorded apart as shards 1/2 and 2/2, or together in one
 * command, whose part `b.test.ts` withholds whole.
 */
function withheldRecipe(apart: boolean): () => string {
  return () => {
    const origin = committed(scratch("contract-ci-withheld"), FILES);
    const parts = join(dirname(origin), "parts");
    if (apart) {
      record(origin, parts, ["a.test.ts"], "1/2");
      record(origin, parts, ["b.test.ts"], "2/2");
    } else {
      record(origin, parts, []);
    }
    return cloneOf(origin, "job");
  };
}

const argv = ["ci", "export", "--parts", "../parts", "--out", "results.json.gz"];

export const CI_CASES: readonly CliCase[] = [
  // Exported 1 test file ...; Left out: 1 test file whose recorded command started a process ...
  { id: "ci-export-withheld-shard", argv, nowMs: NOW, recipe: withheldRecipe(true) },
  // No test file left: stdout empty, exit 1.
  { id: "ci-export-withheld-all", argv, nowMs: NOW, recipe: withheldRecipe(false) },
];
