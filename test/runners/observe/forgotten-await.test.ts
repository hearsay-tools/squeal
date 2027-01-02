import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import type { RunReport } from "../../../src/core/types/runner.js";
import { resolveJest } from "../../../src/runners/jest/resolve.js";
import { runJest } from "../../../src/runners/jest/run/index.js";
import { runNodeTest } from "../../../src/runners/node-test/run/run.js";
import { observeRecorder } from "../../../src/runners/observe/runtime.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { installJest, JEST_MAJORS } from "../../helpers/jest-env.js";
import { openFixture, ref, SLOW } from "../vitest/helpers.js";

/*
 * Row 032-590: a test that forgets the `await` of a failing `open` or
 * `mkdtemp` (032-1329: or `mkdir`) was saved as a pass under Squeal's recorder, in Vitest, Jest and
 * node:test alike, where each runner fails it by itself. `promises.test.ts`
 * has every call; this has what the runners report.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-forgotten-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

/** Below `here`, the test file's folder: the recorder looks at `open` in the worktree alone. */
const CALLS = {
  open: "open(here + '/gone/x')",
  mkdtemp: "mkdtemp(here + '/gone/x-')",
  mkdir: "mkdir(here + '/gone/x')",
};
const ESM =
  'import fs from "node:fs";\nimport { inspect } from "node:util";\nconst here = import.meta.dirname;';
type Call = keyof typeof CALLS;

/**
 * Until `made` has failed, and Node has told of it if nobody handles that. To look at a promise is
 * not to handle it. A fixed time was too short on a busy machine.
 */
const FAILED = `const turn = () => new Promise((done) => setTimeout(done, 5));
  while (inspect(made).includes("<pending>")) await turn();
  await turn();`;

/** One file per way to hold the promise, so an error of one file is that way's alone. */
const bodies = (call: string) => ({
  forgotten: `const made = fs.promises.${call}; ${FAILED}`,
  awaited: `let code; try { await fs.promises.${call}; } catch (error) { code = error.code; }
  if (code !== "ENOENT") throw new Error("not caught: " + code);`,
  attached: `const made = fs.promises.${call}; let code; made.catch((error) => { code = error.code; });
  ${FAILED}
  if (code !== "ENOENT") throw new Error("not caught: " + code);`,
});
type Way = keyof ReturnType<typeof bodies>;
const WAYS: readonly Way[] = ["forgotten", "awaited", "attached"];
/** What each runner says of the three files without a recorder. */
const RIGHT = { forgotten: "ENOENT", awaited: "pass", attached: "pass" };

const pathOf = (way: Way, extension: string) => `test/${way}.test.${extension}`;

const files = (call: Call, head: string, extension: string) =>
  Object.fromEntries(
    WAYS.map((way) => [
      pathOf(way, extension),
      `${head}\ntest("${way}", async () => {\n  ${bodies(CALLS[call])[way]}\n});\n`,
    ]),
  );

/** Each file's verdict: `pass`, or the one error reported on it. */
function verdicts(report: RunReport, extension: string): Record<Way, string> {
  const of = (way: Way) => {
    const path = pathOf(way, extension);
    const errors = [
      ...report.results.filter((r) => r.check.testPath === path).flatMap((r) => r.errors),
      ...report.fileErrors.filter((f) => f.testFile.path === path).flatMap((f) => f.errors),
    ];
    if (errors.length === 0)
      return report.results.some((r) => r.check.testPath === path) ? "pass" : "no result";
    return errors.map((error) => /ENOENT/.exec(error.message)?.[0] ?? error.message).join(" and ");
  };
  return { forgotten: of("forgotten"), awaited: of("awaited"), attached: of("attached") };
}

function tree(contents: Readonly<Record<string, string>>): AbsolutePath {
  const root = join(scratch, randomUUID());
  for (const [path, text] of Object.entries(contents)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root as AbsolutePath;
}

const EACH = Object.keys(CALLS) as Call[];

describe("a test that forgets the await of a failing call (032-590)", SLOW, () => {
  describe.each([true, false])("in Vitest, observed: %s", (observed) => {
    it.each(EACH)("fails by its unhandled error alone: %s", async (call) => {
      const head = `${ESM}\nimport { test } from "vitest";`;
      const fx = await openFixture("observed", files(call, head, "ts"), (root) =>
        createVitestAdapter({ root, observe: () => observed }),
      );
      const refs = WAYS.map((way) => ref(pathOf(way, "ts"), "forks"));
      const report = await fx.adapter.run(refs, fx.runOptions());
      expect(verdicts(report, "ts")).toEqual(RIGHT);
    });
  });

  describe.each(JEST_MAJORS)("in Jest %i", (major) => {
    describe.each([true, false])("observed: %s", (observed) => {
      it.each(EACH)(
        "fails by its unhandled error alone: %s",
        { timeout: 240_000 },
        async (call) => {
          const installed = installJest(major) as AbsolutePath;
          const resolved = resolveJest("fixture", installed, installed);
          if (!resolved.ok) throw new Error(resolved.note);
          const root = tree({
            "jest.config.js": 'module.exports = { testEnvironment: "node" };\n',
            ...files(
              call,
              'const fs = require("node:fs");\nconst { inspect } = require("node:util");\nconst here = __dirname;',
              "js",
            ),
          });
          symlinkSync(join(installed, "node_modules"), join(root, "node_modules"));
          const observe = { recorder: observeRecorder() as string, out: join(root, ".observed") };
          const { report } = await runJest({
            root,
            install: resolved.install,
            project: {
              name: "j",
              config: "jest.config.js",
              include: [],
              exclude: [],
              args: [],
              env: {},
            },
            files: WAYS.map((way) => ({ project: "j", path: pathOf(way, "js") as RelativePath })),
            logDir: join(root, ".log") as AbsolutePath,
            timeoutMs: 60_000,
            cacheDir: join(scratch, "cache") as AbsolutePath,
            observeRuntimePath: null,
            ...(observed
              ? { observe: { ...observe, out: observe.out as AbsolutePath, skip: [] } }
              : {}),
          });
          expect(verdicts(report, "js")).toEqual(RIGHT);
        },
      );
    });
  });

  // node:test's own recorder is in every run; `observeIgnored` adds the other one.
  describe.each([true, false])("in node:test, observed: %s", (observeIgnored) => {
    it.each(EACH)("fails by its unhandled error alone: %s", async (call) => {
      const head = `${ESM}\nimport { test } from "node:test";`;
      const root = tree(files(call, head, "mjs"));
      const { report } = await runNodeTest({
        root,
        project: {
          name: "n",
          node: process.execPath,
          argv: [],
          env: {},
          include: ["test/*.test.mjs"],
        },
        files: WAYS.map((way) => ({ project: "n", path: pathOf(way, "mjs") })),
        logDir: join(scratch, randomUUID()),
        timeoutMs: 60_000,
        observeIgnored,
      });
      expect(verdicts(report, "mjs")).toEqual(RIGHT);
    });
  });
});
