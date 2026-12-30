import { expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

it(
  "distinguishes a Vite-only load from a file read in the same worker (032-1160)",
  SLOW,
  async () => {
    const fx = await openFixture(
      "basic",
      {
        "vitest.config.ts": 'export default {test:{include:["a.test.ts"]}};',
        "a.test.ts": `import {it} from "vitest"; import fs from "node:fs";
        it("reads", async () => {
          fs.readFileSync(new URL("./dep.js", import.meta.url));
          await import(/* @vite-ignore */ [".", "entry.js"].join("/"));
        });`,
        "entry.js": 'export {value} from "./dep.js";',
        "dep.js": "export const value = 1;",
      },
      (root) => createVitestAdapter({ root, observe: () => true }),
    );
    const report = await fx.adapter.run([ref("a.test.ts")], fx.runOptions());
    expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
    expect(report.observed?.[0]?.modules).toEqual(["dep.js", "entry.js"]);
    expect(report.observed?.[0]?.computedOnly).toEqual(["entry.js"]);
  },
);
