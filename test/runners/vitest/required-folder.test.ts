import { describe, expect, it } from "vitest";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-882: a new `package.json`, or another `main` in it, changes what
 * `require("./src/box")` loads. The closure followed the folder to its `index`
 * and never named the manifest.
 */
const asking = (specifier: string) =>
  `import { createRequire } from "node:module"; import { it } from "vitest"; const require = createRequire(import.meta.url); it("t", () => { require("${specifier}"); });`;

const FILES = {
  "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
  "src/package.json": '{"type":"commonjs"}',
  "src/box/index.js": "",
  "src/full/package.json": '{"main":"entry.js"}',
  "src/full/entry.js": "",
  "box.test.ts": asking("./src/box"),
  "full.test.ts": asking("./src/full"),
  "file.test.ts": asking("./src/box/index"),
};

describe("vitest: a required folder (row 032-882)", SLOW, () => {
  it("brings its package.json into the closure, there or not, and a file brings none", async () => {
    const fx = await openFixture("basic", FILES);
    const manifests = async (test: string) =>
      (await fx.adapter.closure(ref(test))).paths.filter((p) => p.endsWith("/package.json"));
    expect.soft(await manifests("box.test.ts")).toEqual(["src/box/package.json"]);
    expect.soft(await manifests("full.test.ts")).toEqual(["src/full/package.json"]);
    expect.soft(await manifests("file.test.ts")).toEqual([]);
  });
});
