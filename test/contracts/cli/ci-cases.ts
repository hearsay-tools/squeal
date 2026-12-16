import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { expect } from "vitest";
import { SETTLED_VARIABLE } from "../../../src/core/ci/certify.js";
import { readPartsIn } from "../../../src/core/ci/parts.js";
import { EXPORT_NAME } from "../../../src/core/shared/refs.js";
import { decodeBundle } from "../../../src/core/store/transfer-bundle.js";
import { cloneOf, committed, scratch, VITEST } from "../../ci/fixture.js";
import { exportOf, git } from "../../shared/remote.js";
import { NOW } from "../../status/slow-tier-seed.js";
import type { CliCase, CliFixture } from "./cases.js";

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
function withheldRecipe(apart: boolean): () => CliFixture {
  return () => {
    const origin = committed(scratch("contract-ci-withheld"), FILES);
    const parts = join(dirname(origin), "parts");
    if (apart) {
      record(origin, parts, ["a.test.ts"], "1/2");
      record(origin, parts, ["b.test.ts"], "2/2");
    } else {
      record(origin, parts, []);
    }
    // A recorded shard may itself be dirty (e.g. Vitest's untracked cache).
    const inputs = readPartsIn([parts]);
    if (typeof inputs === "string") throw new Error(inputs);
    const dirty = inputs.some(({ part }) => part.header.dirty);
    const cwd = cloneOf(origin, "job");
    return {
      cwd,
      reference() {
        // The absolute output path is part of stdout. Keep the path but not the checkout.
        renameSync(cwd, join(dirname(origin), "binary"));
        return cloneOf(origin, "job");
      },
      verify(root, result) {
        const file = join(root, "results.json.gz");
        expect(result.code, result.stderr.toString()).toBe(apart ? 0 : 1);
        if (apart) {
          expect(decodeBundle(readFileSync(file))).toMatchObject({
            header: { dirty, commit: git(origin, ["rev-parse", "HEAD"]), createdAt: NOW },
            testFiles: [{ path: "a.test.ts" }],
          });
        } else expect(existsSync(file)).toBe(false);
      },
    };
  };
}

/** Record must preserve its child's stdout and nonzero exit, even with no test parts. */
function recordExit(): CliFixture {
  const origin = committed(scratch("contract-ci-record"), {
    "child.cjs": 'console.log("child output"); process.exitCode = 7;\n',
  });
  return {
    cwd: cloneOf(origin, "binary"),
    reference: () => cloneOf(origin, "reference"),
    verify(_, result) {
      expect(result.code, result.stderr.toString()).toBe(7);
      expect(result.stdout.toString()).toBe("child output\n");
    },
  };
}

/** A separate, local-only bare origin on each side, both starting at the same commit. */
function publish(): CliFixture {
  const dir = scratch("contract-ci-publish");
  const source = committed(dir, { "a.ts": "export const a = 1;\n" });
  const sha = git(source, ["rev-parse", "HEAD"]);
  const bytes = exportOf(sha);
  function checkout(name: string) {
    const bare = join(dir, `${name}.git`);
    git(dir, ["clone", "-q", "--bare", source, bare]);
    const cwd = cloneOf(bare, name);
    writeFileSync(join(cwd, "results.gz"), bytes);
    return cwd;
  }
  return {
    cwd: checkout("binary"),
    reference: () => checkout("reference"),
    env: { GITHUB_EVENT_NAME: "push", GIT_ALLOW_PROTOCOL: "file" },
    verify(cwd, result) {
      expect(result.code, result.stderr.toString()).toBe(0);
      const bare = git(cwd, ["remote", "get-url", "origin"]);
      const published = execFileSync(
        "git",
        ["cat-file", "blob", `refs/squeal/${sha}:${EXPORT_NAME}`],
        { cwd: bare },
      );
      expect(published).toEqual(bytes);
    },
  };
}

const argv = ["ci", "export", "--parts", "../parts", "--out", "results.json.gz"];

export const CI_CASES: readonly CliCase[] = [
  {
    id: "ci-record-exit",
    argv: ["ci", "record", "--out", "parts", "--", process.execPath, "child.cjs"],
    nowMs: NOW,
    recipe: recordExit,
    ownProcess: true, // Inherited child stdio must go to the captured pipe, not Vitest.
  },
  {
    id: "ci-publish-local",
    argv: ["ci", "publish", "results.gz"],
    nowMs: NOW,
    recipe: publish,
    ownProcess: true,
  },
  // Exported 1 test file ...; Left out: 1 test file whose recorded command started a process ...
  { id: "ci-export-withheld-shard", argv, nowMs: NOW, recipe: withheldRecipe(true) },
  // No test file left: stdout empty, exit 1.
  { id: "ci-export-withheld-all", argv, nowMs: NOW, recipe: withheldRecipe(false) },
];
