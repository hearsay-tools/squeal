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
];
