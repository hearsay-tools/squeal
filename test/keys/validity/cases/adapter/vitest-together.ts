import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case } from "../../case.js";

/*
 * Row 032-994: the closures that wait for the runner host are walked in one
 * turn. Three test files that share a module are asked at one time, with one
 * of a project the config does not have. The first walk is held in a
 * transform while a file the instance read once is heard touched, so what was
 * walked beside the first is walked again on a new instance. A closed adapter
 * refuses them all. Every closure equals the last release's, which walks them
 * one after the other.
 */

const ref = (path: string, project = ""): TestFileRef => ({ project, path });

const test = (from: string) =>
  [
    'import { expect, it } from "vitest";',
    `import { value } from "${from}";`,
    'it("has a value", () => expect(value).toBeGreaterThan(0));',
    "",
  ].join("\n");

const CONFIG = [
  'import { existsSync, writeFileSync } from "node:fs";',
  'import { setTimeout as delay } from "node:timers/promises";',
  "export default {",
  '  test: { include: ["test/**/*.test.ts"], testTimeout: 60_000 },',
  "  plugins: [{",
  '    name: "holds",',
  "    async transform(_: string, id: string) {",
  '      if (!id.includes("/src/") || !existsSync($HOLD)) return;',
  '      writeFileSync($STARTED, "");',
  "      while (existsSync($HOLD)) await delay(5);",
  "    },",
  "  }],",
  "};",
  "",
].join("\n");

const FILES: Readonly<Record<string, string>> = {
  "package.json": '{ "name": "validity-vitest-together", "private": true, "type": "module" }\n',
  "vitest.config.ts": CONFIG,
  "src/dep.ts": "export const dep = 1;\n",
  "src/a.ts": 'import { dep } from "./dep.js";\nexport const value = dep;\n',
  "src/b.ts": 'import { dep } from "./dep.js";\nexport const value = dep + 1;\n',
  "src/c.ts": 'export const value = 1;\nexport const later = () => import("./later.js");\n',
  "test/a.test.ts": test("../src/a.js"),
  "test/b.test.ts": test("../src/b.js"),
  "test/c.test.ts": test("../src/c.js"),
};

export const VITEST_TOGETHER: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "closures asked at one time, with a touch during the first walk (row 032-994)",
    why: "032-994: closures that wait are walked in one turn, and again after a touch; their paths and packages, which key them, equal the last release's",
    input: {
      files: FILES,
      together: {
        closures: [
          ref("test/a.test.ts"),
          ref("test/b.test.ts"),
          ref("test/c.test.ts"),
          ref("test/a.test.ts", "nowhere"),
        ],
        touched: "package.json",
      },
      runs: [],
    },
  },
];
