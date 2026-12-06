import type { Case } from "../../case.js";

/*
 * Review 0.1.767 B2 (row 011-493, 011 C4 case 2 and C14): a named request's
 * touch (`InvalidatedPath.named`) wrote nothing, so the candidate's
 * node:test adapter rebuilds no graph for it and only lists a test file its
 * listing lacks. The last release hears it as a touch, which rebuilds the
 * graph and lists from the same disk: every key must read alike.
 */

const lines = (...text: string[]) => `${text.join("\n")}\n`;

const PACKAGE = `${JSON.stringify({ name: "validity", type: "module" })}\n`;
const PASSING = lines('import { test } from "node:test";', "", 'test("passes", () => {});');

const READS: Readonly<Record<string, string>> = {
  "package.json": PACKAGE,
  "src/dep.mjs": "export const value = 1;\n",
  "test/reads.test.mjs": lines(
    'import assert from "node:assert/strict";',
    'import { test } from "node:test";',
    'import { value } from "../src/dep.mjs";',
    "",
    'test("reads", () => assert.equal(value, 1));',
  ),
};

export const NODE_TEST_NAMED: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "a named touch of package.json and of a read file, disk unchanged (review 0.1.767 B2)",
    why: "011-493: the candidate takes a named touch apart and keeps its graph and listing; the last release rebuilds the graph from the same disk; the listing, closures and static checks key alike",
    input: {
      files: READS,
      runs: [
        {
          files: ["test/reads.test.mjs"],
          named: [{ path: "package.json" }, { path: "src/dep.mjs" }],
        },
      ],
    },
  },
  {
    kind: "adapter:node-test",
    name: "a named touch of a test file the listing lacks lists it (review 0.1.767 B2)",
    why: "011-493 (011 C4 case 2): the candidate lists a named path its globs include and its listing lacks; the last release lists again at any touch; the file is listed, keyed and run alike",
    input: {
      files: READS,
      runs: [
        { files: ["test/reads.test.mjs"] },
        {
          files: ["test/added.test.mjs"],
          named: [{ path: "test/added.test.mjs", text: PASSING }],
        },
      ],
    },
  },
  {
    kind: "adapter:node-test",
    name: "a named touch reaches a project whose cwd is missing (review 0.1.767 B2)",
    why: "011-493: a project that did not start does not try again for a named touch, which wrote nothing; the last release tries only when the cwd is a directory, which it is not; the unavailable environment keys alike",
    input: {
      files: { "package.json": PACKAGE },
      cwd: "packages/missing",
      runs: [{ files: [], named: [{ path: "packages/missing/test/a.test.mjs" }] }],
    },
  },
];
