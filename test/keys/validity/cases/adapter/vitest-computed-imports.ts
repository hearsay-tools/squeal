import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-621: the files that an import by a computed name loaded are reads.
 * They join the file's key after the run, so what is stored under equal keys
 * is alike.
 */

const lines = (...text: string[]) => `${text.join("\n")}\n`;

const loads = (specifier: string) =>
  lines(
    'import { expect, test } from "vitest";',
    'test("loads", async () => {',
    `  const { value } = await import(/* @vite-ignore */ ${specifier});`,
    "  expect(value).toBe(1);",
    `  await import(/* @vite-ignore */ ${specifier});`,
    "});",
  );

const FILES: Readonly<Record<string, string>> = {
  "package.json": '{ "name": "validity-computed", "private": true, "type": "module" }\n',
  "vitest.config.ts":
    'export default { resolve: { alias: { "~lib": import.meta.dirname + "/lib" } }, test: { include: ["*.test.ts"] } };\n',
  "lib/value.ts": 'export { value } from "./deep";\n',
  "lib/deep.ts": "export const value = 1;\n",
  "lib/broken.ts": "export const value = ;\n",
  "nested.ts":
    'export const { value } = await import(/* @vite-ignore */ ["./lib", "value"].join("/"));\n',
  "alias.test.ts": loads('["~lib", "value"].join("/")'),
  "broken.test.ts": lines(
    'import { expect, test } from "vitest";',
    'test("does not parse", () =>',
    '  expect(import(/* @vite-ignore */ ["./lib", "broken.ts"].join("/"))).rejects.toThrow());',
  ),
  "held.test.ts": HELD,
  "nested.test.ts": loads('["./nested", "ts"].join(".")'),
  "relative.test.ts": loads('["./lib", "value"].join("/")'),
};

export const VITEST_COMPUTED_IMPORTS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "computed imports that find their file (row 032-621)",
    why: "032-621: a relative and an aliased name, a module that itself loads one, and one that does not parse; the loads are no part of what the run stores",
    input: {
      observe: true,
      files: FILES,
      runs: [
        {
          files: Object.keys(FILES)
            .filter((path) => path.endsWith(".test.ts"))
            .map((path) => ({ project: "", path })),
          touched: [],
        },
      ],
    },
  },
  {
    kind: "adapter:vitest",
    name: "computed imports beside a linked package (032-1160)",
    why: "An additive remote proof marker must not change local validity or which modules the run observes.",
    input: {
      observe: true,
      files: {
        "package.json": '{"name":"computed-links","private":true,"type":"module"}',
        "value.ts": "export const value = 1;",
        "a.test.ts": loads('[".", "value.ts"].join("/")'),
        "held.test.ts": HELD,
      },
      linkedPackages: { "other/index.js": "export const value = 2;" },
      runs: [
        {
          files: ["a.test.ts", "held.test.ts"].map((path) => ({ project: "", path })),
          touched: [],
        },
      ],
    },
  },
  {
    kind: "adapter:vitest",
    name: "a module that the test writes again between computed imports (032-1374)",
    why: "032-1374: Vite's module is dropped before such an import if the file has other bytes. What the run says and stores is alike.",
    input: {
      observe: true,
      files: {
        "package.json": '{"name":"computed-again","private":true,"type":"module"}',
        "a.test.ts": lines(
          'import { writeFileSync } from "node:fs";',
          'import { expect, test } from "vitest";',
          'test("writes", async () => {',
          '  const file = import.meta.dirname + "/made.mjs";',
          '  for (const value of ["1", "1", "2"]) {',
          '    writeFileSync(file, "export default " + value);',
          '    const loaded = await import(/* @vite-ignore */ file + "?" + performance.now());',
          "    expect(loaded.default).toBe(Number(value));",
          "  }",
          "});",
        ),
        "held.test.ts": HELD,
      },
      runs: [
        {
          files: ["a.test.ts", "held.test.ts"].map((path) => ({ project: "", path })),
          touched: [],
        },
      ],
    },
  },
  {
    kind: "adapter:vitest",
    name: "modules that the test wrote whole before it imported them (032-1196)",
    why: "032-1196: only a proof about a module is added to what the run observes, the list of reads is the same. One that imports a built-in module of Node has it, one that imports a file has not.",
    input: {
      observe: true,
      files: {
        "package.json": '{"name":"computed-own","private":true,"type":"module"}',
        "value.mjs": "export const value = 1;",
        "a.test.ts": lines(
          'import { writeFileSync } from "node:fs";',
          'import { expect, test } from "vitest";',
          "const text = {",
          "  own: 'import { sep } from \"node:path\"; export const value = sep.length;',",
          "  below: 'export { value } from \"./value.mjs\";',",
          "};",
          'test.each(Object.entries(text))("%s", async (name, code) => {',
          '  const file = import.meta.dirname + "/made-" + name + ".mjs";',
          "  writeFileSync(file, code);",
          "  expect((await import(/* @vite-ignore */ file)).value).toBe(1);",
          "});",
        ),
        "held.test.ts": HELD,
      },
      runs: [
        {
          files: ["a.test.ts", "held.test.ts"].map((path) => ({ project: "", path })),
          touched: [],
        },
      ],
    },
  },
];
