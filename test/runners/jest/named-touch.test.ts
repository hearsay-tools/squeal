import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { JestProject } from "../../../src/core/types/policy-jest.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { createJestAdapter } from "../../../src/runners/jest/adapter.js";
import { installJest, JEST_MAJORS, type JestMajor } from "../../helpers/jest-env.js";

/*
 * Review 0.1.767 B2 on Jest (row 011-493, 011 C4 case 2 and C14): a touch a
 * named request sends (`InvalidatedPath.named`) wrote nothing, so it reopens
 * no project, recycles no warm worker and invalidates no graph, also for the
 * config or `package.json`; it lists again only for a path that may be a test
 * file of the project and is not listed, and says so. The file it lists is an
 * add the runner missed, so the warm pool takes it as it takes an add.
 */

const PROJECT: JestProject = {
  name: "app",
  config: "jest.config.js",
  include: [],
  exclude: [],
  args: [],
  env: {},
};
const FILES: Readonly<Record<string, string>> = {
  "package.json": `{ "name": "app", "private": true }\n`,
  "jest.config.js": `module.exports = { testEnvironment: "node", testMatch: ["<rootDir>/test/**/*.test.js"] };\n`,
  "src/a.js": "exports.a = 1;\n",
  "src/b.js": "exports.b = 2;\n",
  "test/a.test.js": `const { a } = require("../src/a");\ntest("a", () => expect(a).toBe(1));\n`,
};
const SLOW = { timeout: 240_000 };
const MAJOR: JestMajor = JEST_MAJORS.at(-1) ?? 30;

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-jest-named-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
let runs = 0;

const ref = (path: string): TestFileRef => ({ project: "app", path });
const named = (path: string) => ({ path, kind: "touch", named: true }) as const;

function worktree(): AbsolutePath {
  const root = join(scratch, "tree");
  for (const [path, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  mkdirSync(join(root, "node_modules"));
  symlinkSync(
    realpathSync(join(installJest(MAJOR), "node_modules/jest")),
    join(root, "node_modules/jest"),
  );
  return root as AbsolutePath;
}

/** The warm worker of each batch of a run, and its outcomes. */
async function run(adapter: RunnerAdapter, files: readonly TestFileRef[]) {
  const logDir = join(scratch, `logs-${runs++}`);
  const report = await adapter.run(files, { runId: `run-${runs}`, logDir, timeoutMs: 120_000 });
  const log = JSON.parse(readFileSync(join(logDir, "jest", "app", "run.json"), "utf8")) as {
    batches: { worker: number | null }[];
  };
  const outcomes = report.results.map((r) => `${r.check.testPath} ${r.outcome}`);
  return { workers: log.batches.map((b) => b.worker), outcomes };
}

describe(`a named touch on Jest ${MAJOR} (review 0.1.767 B2)`, () => {
  it(
    "reopens nothing and keeps the worker for read paths; lists an unlisted test file",
    SLOW,
    async () => {
      const root = worktree();
      const adapter = await createJestAdapter(PROJECT, {
        root,
        cacheDir: join(scratch, "cache") as AbsolutePath,
      });
      onTestFinished(() => adapter.close());
      const A = ref("test/a.test.js");
      const first = await run(adapter, [A]);
      expect(first.workers).toEqual([expect.any(Number)]);
      const before = (await adapter.closure(A)).paths;
      // An edit no invalidation told: only a graph invalidated would see it.
      writeFileSync(join(root, "src/a.js"), `exports.a = require("./b").b - 1;\n`);

      const paths = ["jest.config.js", "package.json", "src/a.js"].map(named);
      expect(await adapter.invalidate(paths)).toEqual({ recreatedProjects: [] });
      expect((await adapter.closure(A)).paths).toEqual(before);
      expect((await run(adapter, [A])).workers).toEqual(first.workers);

      const ADDED = ref("test/added.test.js");
      writeFileSync(join(root, ADDED.path), `test("added", () => expect(1).toBe(1));\n`);
      expect(await adapter.invalidate([named(ADDED.path)])).toEqual({
        recreatedProjects: [],
        relist: true,
      });
      expect(await adapter.testFiles()).toEqual([A, ADDED]);
      expect((await run(adapter, [ADDED])).outcomes).toEqual(["test/added.test.js pass"]);
    },
  );
});
