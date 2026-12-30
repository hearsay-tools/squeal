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
    name: "a test rewrites and imports a module (032-1196)",
    why: "The source proof distinguishes a named import from a computed one without changing the outcome of either.",
    input: {
      observe: true,
      files: {
        "package.json": '{"name":"regenerated","private":true,"type":"module"}',
        "vitest.config.ts": 'export default { test: { globalSetup: "./boot.ts" } };',
        "boot.ts": lines(
          'import { writeFileSync } from "node:fs";',
          'export default () => { writeFileSync(new URL("./boot.mjs", import.meta.url), "export default 1"); };',
        ),
        "a.test.ts": lines(
          'import { expect, test } from "vitest";',
          'import { writeFileSync } from "node:fs";',
          'test("loads", async () => {',
          '  writeFileSync(new URL("./built.mjs", import.meta.url), "export default 1");',
          '  expect((await import("./boot.mjs")).default).toBe(1);',
          '  expect((await import(/* @vite-ignore */ [".", "built.mjs"].join("/"))).default).toBe(1);',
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
