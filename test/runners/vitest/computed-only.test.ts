import { mkdirSync, symlinkSync } from "node:fs";
import { join } from "node:path";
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

it("does not exempt an in-tree package reached through a link (032-1160)", SLOW, async () => {
  const fx = await openFixture(
    "basic",
    {
      "vitest.config.ts": 'export default {test:{include:["a.test.ts"]}};',
      "a.test.ts": `import {it} from "vitest";
        it("imports", async () => { await import(/* @vite-ignore */ ["guest", "pkg"].join("-")); });`,
      "output/pkg/package.json": '{"name":"guest-pkg","type":"module","exports":"./index.js"}',
      "output/pkg/index.js": "export const value = 1;",
    },
    (root) => {
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(join(root, "output/pkg"), join(root, "node_modules/guest-pkg"));
      return createVitestAdapter({ root, observe: () => true });
    },
  );
  const report = await fx.adapter.run([ref("a.test.ts")], fx.runOptions());
  expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
  expect(report.observed?.[0]?.modules).toContain("output/pkg/index.js");
  expect(report.observed?.[0]?.computedOnly ?? []).not.toContain("output/pkg/index.js");
});

it("does not vouch for a generated module the worker also read (032-1196)", SLOW, async () => {
  const fx = await openFixture(
    "basic",
    {
      "vitest.config.ts": 'export default {test:{include:["a.test.ts"]}};',
      "a.test.ts": `import {it} from "vitest"; import fs from "node:fs";
        it("reads", async () => {
          for (const p of ["./plain.js", "./mixed.js"]) {
            fs.writeFileSync(new URL(p, import.meta.url), "export default 1");
            if (p === "./mixed.js") fs.readFileSync(new URL(p, import.meta.url));
            await import(/* @vite-ignore */ p);
          }
        });`,
    },
    (root) => createVitestAdapter({ root, observe: () => true }),
  );
  const report = await fx.adapter.run([ref("a.test.ts")], fx.runOptions());
  expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
  expect(report.observed?.[0]?.moduleSources).toEqual({
    "plain.js": "55bb2097431e9e0aca214f48b9b485006ddbd436",
  });
});
