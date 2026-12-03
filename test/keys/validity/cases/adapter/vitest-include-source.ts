import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case } from "../../case.js";

/*
 * Row 011-486 (gh-348): under `includeSource`, Vitest reads a file that
 * matches it to see whether it holds in-source tests. The adapter asks that
 * of each added or deleted path, and a deleted one cannot be read: the last
 * release threw `ENOENT` from `invalidate` before it dropped the test-file
 * listing. The candidate counts the deleted file as one that may have held
 * tests, drops the listing, and reads the closure again as before.
 */

const ref = (path: string): TestFileRef => ({ project: "", path });

const FILES: Readonly<Record<string, string>> = {
  "package.json":
    '{ "name": "validity-vitest-include-source", "private": true, "type": "module" }\n',
  "vitest.config.ts": [
    "export default {",
    '  test: { include: ["test/**/*.test.ts"], includeSource: ["src/**/*.ts"], testTimeout: 60_000 },',
    "};",
    "",
  ].join("\n"),
  "src/lib.ts": "export const value = 1;\n",
  "src/gone.ts": "export const gone = 1;\n",
  "test/a.test.ts": [
    'import { expect, it } from "vitest";',
    'import { value } from "../src/lib.js";',
    'it("a", () => expect(value).toBe(1));',
    "",
  ].join("\n"),
};

export const VITEST_INCLUDE_SOURCE: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a source file deleted under includeSource, then a closure read again (row 011-486)",
    why: "011-486 (gh-348): the candidate's invalidate of a deleted file under includeSource drops the test-file listing and throws nothing; the last release threw ENOENT reading it, after the first closure and before any run, so it stored nothing a key of the second closure finds",
    lastThrows: "ENOENT: no such file or directory, open",
    input: {
      files: FILES,
      closures: [ref("test/a.test.ts")],
      closuresAfter: {
        edits: [{ path: "src/gone.ts", text: null }],
        closures: [ref("test/a.test.ts")],
      },
      runs: [],
    },
  },
];
