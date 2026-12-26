import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-772: what a plugin reads for a virtual module, and what the module
 * imports in vain, are reads of the test files that reach it. They join the
 * file's key after the run.
 */

const CONFIG = `import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
const at = (path) => fileURLToPath(new URL(path, import.meta.url));
export default {
  resolve: { alias: { "@gone": at("./src/gone.ts"), "@far": at("./src/none/gone.ts") } },
  test: { include: ["*.test.ts"] },
  plugins: [{
    name: "virtual",
    resolveId: (id) => (id === "virtual:hub" ? "\\0virtual:hub" : undefined),
    load(id) {
      if (id !== "\\0virtual:hub") return undefined;
      const text = ["./src/data.txt", "./src/none.txt"].map((path) => {
        this.addWatchFile(at(path));
        return existsSync(at(path)) ? readFileSync(at(path), "utf8") : "nothing";
      });
      return "export const text = " + JSON.stringify(text.join()) + "; export const load = () => [import('@gone'), import('@far')];";
    },
  }],
};
`;

/** Row 032-771: what a new file takes over behind a virtual module. */
const TAKEN = `const at = import.meta.dirname;
const code = {
  "virtual:hub": 'export { which } from "@/thing"; export { between } from "/src/between.ts"; import "virtual:next";',
  "virtual:next": 'import "virtual:hub"; export const load = () => import("@/late");',
  "virtual:broken": "export const = ;",
};
export default {
  resolve: { alias: { "@": at + "/src" } },
  test: { include: ["*.test.ts"] },
  plugins: [{
    name: "virtual",
    resolveId: (id) => (id in code ? "\\0" + id : undefined),
    load: (id) => (id.startsWith("\\0virtual:") ? code[id.slice(1)] : undefined),
  }],
};
`;
const HUB = [{ project: "", path: "hub.test.ts" }];

export const VITEST_VIRTUAL_READS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a virtual module's files, there and missing (row 032-772)",
    why: "032-772: a test that reached a missing file by a virtual module had no result; the files the plugin read are no part of what the run stores",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-virtual", "private": true, "type": "module" }\n',
        "vitest.config.ts": CONFIG,
        "src/data.txt": "data",
        "hub.test.ts": [
          'import { expect, test } from "vitest";',
          'import { load, text } from "virtual:hub";',
          'test("reads", () => expect(text).toBe("data,nothing"));',
          'test("finds none", async () => {',
          '  for (const loaded of await Promise.allSettled(load())) expect(loaded.status).toBe("rejected");',
          "});",
          "",
        ].join("\n"),
        "writes.test.ts": [
          'import { writeFileSync } from "node:fs";',
          'import { test } from "vitest";',
          'import "virtual:hub";',
          'test("writes", () => writeFileSync(import.meta.dirname + "/src/data.txt", "written"));',
          "",
        ].join("\n"),
        "plain.test.ts": 'import { test } from "vitest";\ntest("passes", () => {});\n',
        // The marker of a held run is written beside it, so what is missing is in a folder of its own.
        "held.test.ts": `import "virtual:hub";\n${HELD}`,
      },
      runs: [
        {
          files: ["held", "hub", "plain"].map((name) => ({ project: "", path: `${name}.test.ts` })),
          touched: [],
        },
        {
          files: [{ project: "", path: "held.test.ts" }],
          touched: [],
          edits: [
            { path: "src/other.txt", text: "beside" },
            { path: "src/data.txt", text: "changed" },
          ],
        },
        {
          files: ["held", "writes"].map((name) => ({ project: "", path: `${name}.test.ts` })),
          touched: [],
        },
      ],
    },
  },
  {
    kind: "adapter:vitest",
    name: "a new file takes over an import behind a virtual module (row 032-771)",
    why: "032-771: the closure goes on through a virtual module's static imports and the report names what could take over its dynamic ones, so a key names more than the last release's and no equal key stands for another result",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-taken", "private": true, "type": "module" }\n',
        "vitest.config.ts": TAKEN,
        "src/thing.ts": 'export const which = "old";\n',
        "src/late.ts": "export const late = 1;\n",
        "src/between.ts": 'export { which as between } from "@/thing";\n',
        "hub.test.ts": [
          'import { expect, test } from "vitest";',
          'import { between, which } from "virtual:hub";',
          'import { load } from "virtual:next";',
          'test("reads", () => expect([which, between]).toEqual(["old", "old"]));',
          'test("loads", async () => expect((await load()).late).toBe(1));',
          "",
        ].join("\n"),
        "broken.test.ts": 'import "virtual:broken";\n',
      },
      closures: [...HUB, { project: "", path: "broken.test.ts" }],
      closuresAfter: {
        edits: [
          { path: "src/thing.js", text: 'export const which = "new";\n' },
          { path: "src/thing.js", text: null },
        ],
        closures: HUB,
      },
      runs: [{ files: HUB, touched: [], unwaited: true }],
    },
  },
];
