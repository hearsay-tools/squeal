import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-957: the names that an import by a computed name missed are told as
 * `absent`. They stay reads and join the key as before.
 */

const test = (...body: readonly string[]) =>
  [
    'import { mkdtempSync, rmSync, writeFileSync } from "node:fs";',
    'import { tmpdir } from "node:os";',
    'import { expect, test } from "vitest";',
    "const load = (name: string) =>",
    "  import(/* @vite-ignore */ name).then((module) => module.value, () => 0);",
    'test("loads", async () => {',
    ...body,
    "});",
    "",
  ].join("\n");

const TESTS = ["held", "beside", "gone", "named", "outside"].map((name) => ({
  project: "",
  path: `${name}.test.ts`,
}));

export const VITEST_MISSED_IMPORTS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "names that a computed import missed (row 032-957)",
    why: "032-957, 032-1337: modules in a new temporary folder that load, fail, miss a neighbour or are not there, a missing folder and what stands beside a folder or a file; the mark for them is no part of a key or of what the run stores",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-missed", "private": true, "type": "module" }\n',
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "lib/box/index.ts": "export const value = 1;\n",
        "lib/one.ts": "export const value = 1;\n",
        "beside.test.ts": test('  expect(await load(["./lib", "box"].join("/"))).toBe(1);'),
        "gone.test.ts": test('  expect(await load(["./gen", "deep", "m"].join("/"))).toBe(0);'),
        "held.test.ts": HELD,
        "named.test.ts": test('  expect(await load(["./lib", "one"].join("/"))).toBe(1);'),
        "outside.test.ts": test(
          '  const folder = mkdtempSync(tmpdir() + "/missed-");',
          '  writeFileSync(folder + "/m.mjs", "export const value = 1;");',
          '  expect(await load(folder + "/m.mjs")).toBe(1);',
          '  writeFileSync(folder + "/broken.mjs", "export default (;");',
          '  expect(await load(folder + "/broken.mjs")).toBe(0);',
          '  expect(await load(folder + "/none.mjs")).toBe(0);',
          '  writeFileSync(folder + "/near.mjs", "import \\"./none.mjs\\"; export const value = 1;");',
          '  expect(await load(folder + "/near.mjs")).toBe(0);',
          "  rmSync(folder, { recursive: true });",
        ),
      },
      runs: [{ files: TESTS, touched: [] }],
    },
  },
];
