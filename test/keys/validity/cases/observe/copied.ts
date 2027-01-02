import type { Case } from "../../case.js";

/*
 * 032-1424 and 032-1437, for which three versions were raised at once: what a test takes from a
 * folder that it copies or moves, or from a file as a blob, and what it does in `node_modules`.
 */

const DATA = { "data/sub/deep.txt": "1\n", "data/value.txt": "1\n" };
const PACKAGE = '{ "name": "copied", "type": "module" }\n';

/** A test that copies `data`, looks at the copy and removes it. */
const copying = (from: string) =>
  [
    'import { cpSync, readdirSync, rmSync } from "node:fs";',
    `import { test } from "${from}";`,
    "",
    'test("copies", () => {',
    '  cpSync("data", "copy", { recursive: true });',
    '  const names = readdirSync("copy").length;',
    '  rmSync("copy", { recursive: true });',
    "  if (names !== 2) throw new Error(String(names));",
    "});",
    "",
  ].join("\n");

export const OBSERVED_COPIES: readonly Case[] = [
  {
    kind: "observe",
    name: "a folder that is moved and put back, and a file opened as a blob",
    why: "032-1424, stands for a raise of RECORDER_VERSION: a pass of such a test was saved without the names and bytes that it took",
    input: {
      files: {
        ...DATA,
        "src/value.js": "module.exports = 1;\n",
        "test/a.test.js": "// the test file the script works for\n",
      },
      testFile: "test/a.test.js",
      script: [
        'const fs = require("node:fs");',
        'fs.renameSync("data", "moved"); fs.readFileSync("moved/value.txt"); fs.renameSync("moved", "data");',
        'fs.openAsBlob("src/value.js");',
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "a folder from mkdtemp that stays, and its name in node_modules",
    why: "032-1437: a name kept there shows the next run the folder, so such a run does not keep its result; the paths are kept as before",
    input: {
      files: {
        "scratch/.keep": "",
        "node_modules/p/index.js": "",
        "test/a.test.js": "// the test file the script works for\n",
      },
      testFile: "test/a.test.js",
      script: [
        'const fs = require("node:fs");',
        'const temp = fs.mkdtempSync("scratch/t-");',
        'fs.statSync("node_modules/p"); fs.closeSync(fs.openSync("node_modules/p/index.js"));',
        'fs.closeSync(fs.openSync("node_modules/last", "w"));',
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
];

export const NODE_TEST_COPIES: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "a test that copies a folder and removes the copy",
    why: "032-1424, stands for a raise of NODE_TEST_ADAPTER_VERSION, as its keys do not hold the recorder's: the last release stored the pass without the names and files of the folder",
    input: {
      files: { ...DATA, "package.json": PACKAGE, "test/a.test.mjs": copying("node:test") },
      runs: [{ files: ["test/a.test.mjs"] }],
    },
  },
];

export const VITEST_COPIES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "an observed test that copies a folder and removes the copy",
    why: "032-1424, stands for a raise of VITEST_ADAPTER_VERSION, since `squeal ci record` records without `observe.runtimeInputs` too: the last release stored the pass without the names and files of the folder",
    input: {
      observe: true,
      files: {
        ...DATA,
        "package.json": PACKAGE,
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "copy.test.ts": copying("vitest"),
      },
      runs: [{ files: [{ project: "", path: "copy.test.ts" }], touched: [] }],
    },
  },
];
