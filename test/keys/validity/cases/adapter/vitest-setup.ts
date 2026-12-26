import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case, VitestInput } from "../../case.js";

/*
 * Row 032-788: a worker that keeps its modules evaluates a setup file again for
 * each test file. Until then it did so for its first one only, after Squeal had
 * walked the imports, and each later test ran without the hooks. Such a
 * project's environment has a mark. No other one has, and there nothing may move.
 */
const TESTS = ["a", "b", "c"].map((n): TestFileRef => ({ project: "", path: `test/${n}.test.ts` }));
const TEST = `import { expect, it } from "vitest";
it("has its hook", () => {
  expect(globalThis.fresh).toBe(true);
  globalThis.fresh = false;
});
`;
const input = (options: string): VitestInput => ({
  files: {
    "package.json": '{ "name": "validity-setup", "private": true, "type": "module" }\n',
    "vitest.config.ts": `export default { test: { include: ["test/*.test.ts"], setupFiles: ["./setup.ts"], ${options} } };\n`,
    "setup.ts":
      'import { beforeEach } from "vitest";\nbeforeEach(() => { globalThis.fresh = true; });\n',
    ...Object.fromEntries(TESTS.map(({ path }) => [path, TEST])),
  },
  closures: TESTS,
  environment: true,
  runs: [{ files: TESTS, touched: [], unwaited: true }],
});

export const VITEST_SETUP: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a setup file with isolated test files (row 032-788)",
    why: "032-788: each test file has a worker of its own, so the setup file always ran; the closures, the runs and the environment equal the last release's",
    input: input("isolate: true"),
  },
  {
    kind: "adapter:vitest",
    name: "a setup file in one worker of three test files (row 032-788)",
    why: "032-788: the last release evaluates the setup file for the first test file only, and the other two fail without its hook; the environment has a mark, so what it stored is not believed",
    input: input("isolate: false, maxWorkers: 1"),
  },
];
