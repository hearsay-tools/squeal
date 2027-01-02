import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { createJestAdapter } from "../../../src/runners/jest/adapter.js";
import { installJest, JEST_MAJORS, type JestMajor } from "../../helpers/jest-env.js";

/*
 * 032-1424 on real Jest 29.7.0 and 30.5.2. No later run has a new folder with a millisecond of this
 * one in its name, if the test file took the time itself. `globalSetup` and a test environment run
 * in the process of the tests and can keep one for the next run, and nothing that the file did tells
 * of that.
 */
const KEEP = `const fs = require("fs");
const keep = () => {
  if (!fs.existsSync("out/stamp")) fs.writeFileSync("out/stamp", String(Date.now()));
  const text = fs.readFileSync("out/stamp", "utf8");
  const at = Date.now();
  while (Date.now() <= at + 1);
  return text;
};
`;
const ENVIRONMENT = `${KEEP}const { createRequire } = require("module");
const node = ["jest", "@jest/core", "jest-config", "jest-environment-node"].reduce(
  (from, name) => createRequire(from).resolve(name),
  __filename,
);
const Node = require(node).TestEnvironment;
let stamp;
module.exports = class extends Node {
  async setup() {
    await super.setup();
    this.global.stamp = stamp ??= keep();
  }
};
`;
const test = (stamp: string) => `const fs = require("fs");
const d = "out/" + __filename.at(-9) + "-" + (${stamp});
require("./dep");
fs.mkdirSync(d);
fs.existsSync(d + "/f");
test("works", () => {});
`;

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-jest-time-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
let trees = 0;

/** Whether each file made only folders that no later run has, and the times in the names. */
async function run(major: JestMajor, config: string, stamp: string, files: readonly string[]) {
  const root = join(scratch, `tree-${trees++}`) as AbsolutePath;
  mkdirSync(join(root, "out"), { recursive: true });
  mkdirSync(join(root, "node_modules"));
  const modules = realpathSync(join(installJest(major), "node_modules"));
  symlinkSync(realpathSync(join(modules, "jest")), join(root, "node_modules/jest"));
  for (const [path, text] of Object.entries({
    "package.json": "{}",
    "jest.config.js": `module.exports = { ${config} };`,
    "setup.js": `${KEEP}module.exports = () => { process.env.STAMP = keep(); };`,
    "environment.js": ENVIRONMENT,
    "dep.js": "",
    ...Object.fromEntries(files.map((file) => [file, test(stamp)])),
  }))
    writeFileSync(join(root, path), text);
  const project = { name: "app", config: "jest.config.js", include: [], exclude: [], args: [] };
  const adapter = await createJestAdapter(
    { ...project, env: {} },
    { root, cacheDir: `${root}-cache` as AbsolutePath },
  );
  onTestFinished(() => adapter.close());
  const report = await adapter.run(
    files.map((path) => ({ project: "app", path })),
    { runId: "run", logDir: `${root}-logs` as AbsolutePath, timeoutMs: 120_000 },
  );
  expect(report.fileErrors).toEqual([]);
  expect(report.results.map(({ outcome }) => outcome)).toEqual(files.map(() => "pass"));
  const own = files.map((file) => report.observed?.find((row) => row.testFile.path === file));
  expect(own.map((row) => row?.made?.length)).toEqual(files.map(() => 1));
  const names = readdirSync(join(root, "out")).filter((name) => /^[ab]-/.test(name));
  return { own: own.map((row) => row?.unshown), times: names.map((name) => name.slice(2)) };
}

describe.each(JEST_MAJORS)(
  "a new folder with the time in its name on Jest %i",
  {
    timeout: 240_000,
  },
  (major) => {
    const two = ["a.test.js", "b.test.js"];

    it("is not new with a time that `globalSetup` took", async () => {
      const config = 'globalSetup: "<rootDir>/setup.js"';
      expect((await run(major, config, "process.env.STAMP", ["a.test.js"])).own).toEqual([
        undefined,
      ]);
    });

    it("is not new for two files that get the time of one test environment", async () => {
      const config = 'testEnvironment: "<rootDir>/environment.js"';
      const { own, times } = await run(major, config, "stamp", two);
      expect(times[0]).toBe(times[1]);
      expect(own).toEqual([undefined, undefined]);
    });

    it("is new with a time of the file, also if it loads a module after it took that", async () => {
      expect((await run(major, "", "Date.now()", two)).own).toEqual([true, true]);
    });
  },
);
