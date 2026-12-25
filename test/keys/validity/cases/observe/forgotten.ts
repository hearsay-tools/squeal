import type { Case } from "../../case.js";

/*
 * A test that forgets to await a failing `open` (row 032-590; `mkdtemp` fails alike).
 * Without Squeal the failure is unhandled and the test fails. The recorders
 * had marked it as handled, so the last release stored a pass, under the key
 * the candidate has. These outputs differ on purpose: each case stands for a
 * raise of its version.
 */

const PACKAGE = '{ "name": "validity-forgotten", "private": true, "type": "module" }\n';

const forgotten = (runner: string, call: string) =>
  [
    `import { ${call} } from "node:fs/promises";`,
    `import { test } from "${runner}";`,
    "",
    'test("forgets to await", async () => {',
    `  ${call}(import.meta.dirname + "/gone/x");`,
    "  await new Promise((done) => setTimeout(done, 150));",
    "});",
    "",
  ].join("\n");

/** Each run of the Vitest harness has a file that waits for it. */
const HELD = [
  'import { existsSync, writeFileSync } from "node:fs";',
  'import { test } from "vitest";',
  "",
  'test("holds", async () => {',
  '  writeFileSync($STARTED, "");',
  "  while (existsSync($HOLD)) await new Promise((done) => setTimeout(done, 20));",
  "}, 120_000);",
  "",
].join("\n");

export const OBSERVED_FORGOTTEN: readonly Case[] = [
  {
    kind: "observe",
    name: "an open that fails with nobody awaiting it",
    why: "032-590, stands for a raise of RECORDER_VERSION: the process hears of the unhandled failure, as it does without the recorder, and what it does then is recorded",
    input: {
      files: { "in.txt": "1\n", "test/a.test.js": "// the test file the script works for\n" },
      testFile: "test/a.test.js",
      script: [
        'const fs = require("node:fs");',
        'process.on("unhandledRejection", () => fs.readFileSync("in.txt"));',
        'fs.promises.open("gone/x");',
      ].join("\n"),
    },
  },
];

export const NODE_TEST_FORGOTTEN: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "a test that forgets to await an open that fails",
    why: "032-590, stands for a raise of NODE_TEST_ADAPTER_VERSION: the last release stored a pass, the candidate stores the failure node:test reports by itself; not a mkdtemp, whose error names random letters and so differs from itself",
    input: {
      files: { "package.json": PACKAGE, "test/a.test.mjs": forgotten("node:test", "open") },
      runs: [{ files: ["test/a.test.mjs"] }],
    },
  },
];

export const VITEST_FORGOTTEN: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "an observed test that forgets to await an open that fails",
    why: "032-590, stands for a raise of RECORDER_VERSION, which Vitest's and Jest's observed keys hold, and of VITEST_ADAPTER_VERSION, since `squeal ci record` watches these calls without `observe.runtimeInputs` too: the last release stored a pass, the candidate stores the error Vitest reports on the file by itself; not a mkdtemp, whose error names random letters and so differs from itself",
    input: {
      observe: true,
      files: {
        "package.json": PACKAGE,
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "open.test.ts": forgotten("vitest", "open"),
        "held.test.ts": HELD,
      },
      runs: [
        {
          files: ["open", "held"].map((name) => ({
            project: "",
            path: `${name}.test.ts`,
          })),
          touched: [],
        },
      ],
    },
  },
];
