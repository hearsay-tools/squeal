import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-880: a link in the project that leads outside it. The runners name a
 * module there by its real path, which is no path of the project. The candidate
 * reports it beside the reads (`outside`), for the core to take the result away.
 * What the runs store is alike. Beside them, a `require` of what is not there:
 * with a path, of a folder, and of a package.
 */

const linkedOutside = {
  "x.mjs": "export const x = 1;\n",
  "y.js": "exports.y = 2;\n",
};

const SOURCES = {
  "src/z.mjs": "export const z = 3;\n",
  "src/folder/plain.txt": "no module\n",
};

export const LINKED_OUTSIDE: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "imports through a link that leads outside, and requires that find nothing (row 032-880)",
    why: "032-880: the candidate names the modules behind the link by their real paths, and the paths a failed import looked for; the reads are no part of what the run stores",
    input: {
      files: {
        "package.json": '{ "name": "validity-outside", "type": "module" }\n',
        ...SOURCES,
        "test/a.test.mjs": [
          'import assert from "node:assert/strict";',
          'import { realpathSync } from "node:fs";',
          'import { createRequire } from "node:module";',
          'import { pathToFileURL } from "node:url";',
          'import { test } from "node:test";',
          "",
          "const require = createRequire(import.meta.url);",
          'const from = (name) => import(["..", name].join("/"));',
          'test("loads", async () => {',
          '  assert.equal((await from("sub/x.mjs")).x, 1);',
          '  assert.equal((await from("link.mjs")).x, 1);',
          '  assert.equal((await from("src/z.mjs")).z, 3);',
          '  assert.equal(require("../sub/y").y, 2);',
          '  const real = pathToFileURL(realpathSync("sub/x.mjs")).href;',
          "  assert.equal((await import(real)).x, 1);",
          "});",
          'test("finds none", async () => {',
          '  await assert.rejects(from("src/gone.mjs"));',
          '  await assert.rejects(import(["gone", "package"].join("-")));',
          '  await assert.rejects(import(["file://host:port", "bad.mjs"].join("/")));',
          '  for (const name of ["../src/gone", "../src/folder", "/nowhere/gone", "gone-package"])',
          "    assert.throws(() => require(name));",
          "});",
          "",
        ].join("\n"),
        "test/b.test.mjs": [
          'import assert from "node:assert/strict";',
          'import { test } from "node:test";',
          'import { x } from "../sub/x.mjs";',
          "",
          'test("linked", () => assert.equal(x, 1));',
          "",
        ].join("\n"),
      },
      linkedOutside,
      runs: [{ files: ["test/a.test.mjs", "test/b.test.mjs"] }],
    },
  },
  {
    kind: "adapter:vitest",
    name: "imports through a link that leads outside (row 032-880)",
    why: "032-880: the candidate names the modules behind the link by their real paths, for a static and for a computed import; the runs store alike",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-outside", "private": true, "type": "module" }\n',
        "vitest.config.ts":
          'export default { server: { fs: { strict: false } }, test: { include: ["*.test.ts"] } };\n',
        ...SOURCES,
        "a.test.ts": [
          'import { expect, test } from "vitest";',
          "",
          'const from = (name) => import(/* @vite-ignore */ [".", name].join("/"));',
          'test("loads", async () => {',
          '  expect((await from("sub/x.mjs")).x).toBe(1);',
          '  expect((await from("src/z.mjs")).z).toBe(3);',
          "});",
          "",
        ].join("\n"),
        "b.test.ts": [
          'import { expect, test } from "vitest";',
          'import { x } from "./sub/x.mjs";',
          'import { x as again } from "./link";',
          'test("linked", () => expect(x + again).toBe(2));',
          "",
        ].join("\n"),
        "held.test.ts": HELD,
      },
      linkedOutside,
      runs: [
        {
          files: ["a", "b", "held"].map((name) => ({ project: "", path: `${name}.test.ts` })),
          touched: [],
        },
      ],
      closures: [{ project: "", path: "b.test.ts" }],
    },
  },
];
