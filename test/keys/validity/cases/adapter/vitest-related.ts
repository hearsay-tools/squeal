import type { Case } from "../../case.js";

/*
 * Row 032-580: on Vitest 4 the adapter asks one walk of its own, where Vitest walks the graph once
 * per test file. Which test files a path affects decides which run after an edit, so the answers
 * equal the last release's: through a chain, a ring, a file outside the project's root, a dynamic
 * import, for a file under `node_modules` and one nobody imports.
 */

const spec = (...imports: readonly string[]) =>
  [
    'import { expect, it } from "vitest";',
    ...imports.map((path) => `import ${JSON.stringify(path)};`),
    'it("runs", () => expect(1).toBe(1));',
    "",
  ].join("\n");

const FILES: Readonly<Record<string, string>> = {
  "package.json": '{ "name": "validity-vitest-related", "private": true, "type": "module" }\n',
  "vitest.config.ts": [
    "export default {",
    "  test: {",
    "    projects: [",
    '      { test: { name: "root", include: ["test/*.test.ts"] } },',
    '      { root: "./app", test: { name: "app", include: ["*.test.ts"] } },',
    "    ],",
    "  },",
    "};",
    "",
  ].join("\n"),
  "src/leaf.ts": "export const leaf = 1;\n",
  "src/mid.ts": 'export { leaf } from "./leaf.ts";\n',
  "src/ring-a.ts": 'import "./ring-b.ts";\nimport "./leaf.ts";\n',
  "src/ring-b.ts": 'import "./ring-a.ts";\n',
  "src/lazy.ts": 'export const lazy = () => import("./leaf.ts");\n',
  "src/nobody.ts": "export {};\n",
  "node_modules/inlined/package.json": '{ "name": "inlined", "type": "module", "main": "i.js" }\n',
  "node_modules/inlined/i.js": "export {};\n",
  "test/mid.test.ts": spec("../src/mid.ts", "../src/leaf.ts"),
  "test/ring.test.ts": spec("../src/ring-b.ts", "inlined"),
  "test/lazy.test.ts": spec("../src/lazy.ts"),
  "app/app.test.ts": spec("../src/mid.ts"),
};

export const VITEST_RELATED: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "the test files a path affects on Vitest 4 (row 032-580)",
    why: "032-580: the candidate walks each project's module graph once per edit, the last release once per test file; both name the same test files for every path",
    input: {
      install: "vitest-4.1",
      files: FILES,
      affected: [
        "src/leaf.ts",
        "src/mid.ts",
        "src/ring-a.ts",
        "src/lazy.ts",
        "src/nobody.ts",
        "node_modules/inlined/i.js",
        "test/mid.test.ts",
      ],
      runs: [],
    },
  },
];
