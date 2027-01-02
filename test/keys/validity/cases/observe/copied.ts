import type { Case } from "../../case.js";

/*
 * 032-1424 and 032-1437, for which three versions were raised at once: what a test takes from a
 * folder that it copies or moves, or from a file as a blob, and what it does in `node_modules`.
 */

const DATA = { "data/sub/deep.txt": "1\n", "data/value.txt": "1\n" };
const PACKAGE = '{ "name": "copied", "type": "module" }\n';

/** What the record in `out` has to name once `data` under `root` was copied: a folder and a file in it. */
const NAMED = [
  "const lines = readdirSync(out)",
  '  .flatMap((name) => readFileSync(join(out, name), "utf8").trim().split("\\n"))',
  "  .map((line) => JSON.parse(line));",
  "const has = (kind, path) => lines.some((line) => line[kind]?.includes(join(root, path)));",
  'if (!has("l", "data/sub") || !has("f", "data/sub/deep.txt"))',
  '  throw new Error("the record does not name what the test copied");',
];
const COPY = "cpSync(from, to, { recursive: true }); rmSync(to, { recursive: true });";

/** Copies `data`, and fails where the record of its own run does not name what is in it. */
const VITEST_COPYING = [
  'import { cpSync, readdirSync, readFileSync, rmSync } from "node:fs";',
  'import { join } from "node:path";',
  'import { test } from "vitest";',
  "",
  'test("copies", async () => {',
  "  const root = import.meta.dirname;",
  '  const [from, to] = [join(root, "data"), join(root, "copy")];',
  `  ${COPY}`,
  "  await new Promise((done) => setTimeout(done, 50));",
  "  const { out } = JSON.parse(process.env.SQUEAL_OBSERVE);",
  ...NAMED.map((line) => `  ${line}`),
  "});",
  "",
].join("\n");

/**
 * The same in a process under the recorder of file reads, which a run of node:test has only in
 * `squeal ci record` and a warm-up. It lies beside the one of module loads, which each run has.
 */
const NODE_TEST_COPYING = [
  'import { execFileSync } from "node:child_process";',
  'import { mkdtempSync, readdirSync, readFileSync } from "node:fs";',
  'import { tmpdir } from "node:os";',
  'import { join } from "node:path";',
  'import { test } from "node:test";',
  "",
  'test("copies", () => {',
  '  const root = join(import.meta.dirname, "..");',
  '  const out = mkdtempSync(join(tmpdir(), "record-"));',
  '  const own = /file:[^ "]*\\/recorder\\.cjs/.exec(process.env.NODE_OPTIONS)[0];',
  '  const recorder = new URL("../observe/recorder.cjs", own).href;',
  "  const script = `const { cpSync, rmSync } = require('node:fs');",
  `    const [from, to] = ["data", "copy"]; ${COPY}\`;`,
  '  execFileSync(process.execPath, ["--import", recorder, "-e", script], {',
  "    cwd: root,",
  "    env: { SQUEAL_OBSERVE: JSON.stringify({ out, root, skip: [], file: import.meta.filename }) },",
  "  });",
  ...NAMED.map((line) => `  ${line}`),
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
    why: "032-1424, stands for a raise of NODE_TEST_ADAPTER_VERSION, as its keys do not hold the recorder's: `squeal ci record` exported passes whose proof named neither names nor files of the folder, so this test fails at the last release",
    input: {
      files: { ...DATA, "package.json": PACKAGE, "test/a.test.mjs": NODE_TEST_COPYING },
      runs: [{ files: ["test/a.test.mjs"] }],
    },
  },
];

export const VITEST_COPIES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "an observed test that copies a folder and removes the copy",
    why: "032-1424, stands for a raise of VITEST_ADAPTER_VERSION, since `squeal ci record` records without `observe.runtimeInputs` too: the last release recorded neither names nor files of the folder, so this test fails there, and passes without them were stored",
    input: {
      observe: true,
      files: {
        ...DATA,
        "package.json": PACKAGE,
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "copy.test.ts": VITEST_COPYING,
      },
      runs: [{ files: [{ project: "", path: "copy.test.ts" }], touched: [], unwaited: true }],
    },
  },
];
