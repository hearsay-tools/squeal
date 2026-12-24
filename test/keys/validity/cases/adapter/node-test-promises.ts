import type { Case } from "../../case.js";

/*
 * The module recorder's `fs.promises.mkdtemp` (row 032-590): the test gets the
 * promise after the recorder's look, where the last release gave Node's own
 * with a handler beside it. The directory is recorded as made, as before.
 */

const TEST = [
  'import assert from "node:assert/strict";',
  'import { readFileSync } from "node:fs";',
  'import { mkdtemp } from "node:fs/promises";',
  'import { test } from "node:test";',
  'import { fileURLToPath } from "node:url";',
  "",
  "const here = (name) => fileURLToPath(new URL(name, import.meta.url));",
  "",
  'test("sees the directory it made recorded as written", async () => {',
  '  const made = await mkdtemp(here("./made-"));',
  '  const graph = process.env.SQUEAL_NODE_TEST_GRAPH + "-" + process.pid + ".ndjson";',
  '  const written = readFileSync(graph, "utf8")',
  '    .split("\\n")',
  "    .filter((line) => line.includes('\"written\"'))",
  "    .map((line) => JSON.parse(line).written);",
  "  assert.ok(written.includes(made), JSON.stringify(written));",
  "});",
  'test("handles the failure of one it cannot make", async () => {',
  '  await assert.rejects(mkdtemp(here("./gone/made-")), { code: "ENOENT" });',
  "});",
  "",
].join("\n");

export const NODE_TEST_PROMISES: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "a test whose promise makes a directory, and one whose promise fails (row 032-590)",
    why: "032-590: the module recorder's look at `promises.mkdtemp` comes before the test has its result; the run stores what the last release stored",
    input: {
      files: {
        "package.json": `${JSON.stringify({ name: "validity", type: "module" })}\n`,
        "test/promises.test.mjs": TEST,
      },
      runs: [{ files: ["test/promises.test.mjs"] }],
    },
  },
];
