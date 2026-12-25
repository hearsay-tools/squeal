import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-609: a test that expects an import to fail read the absence of a
 * file. Nothing says so when the test computes the specifier: Vite resolves it
 * in the runner's process, where no recorder looks.
 */

const INSTALLS = ["vitest", "vitest-4.1"];

/** What a computed import of `specifier` (code) finds. */
const fails = (specifier: string) =>
  `import(/* @vite-ignore */ ${specifier}).then(() => "found", () => "missing")`;
const expecting = (value: string, head = "") =>
  `import { expect, it } from "vitest"; ${head} it("finds none", async () => { expect(await ${value}).toBe("missing"); });`;

const FILES = {
  "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
  "relative.test.ts": expecting(fails('[".", "src", "value.ts"].join("/")')),
  "absolute.test.ts": expecting(fails('[import.meta.dirname, "src", "value"].join("/")')),
  "url.test.ts": expecting(fails('new URL("./src/value.ts", import.meta.url).href')),
  "root.test.ts": expecting(fails('["", "src", "value.ts"].join("/")')),
  "src/look.ts": `export const look = () => ${fails('[".", "value.ts"].join("/")')};`,
  "through.test.ts": expecting("look()", 'import { look } from "./src/look";'),
  "src/broken.ts": "export const broken = ;",
  "broken.test.ts": expecting(fails('[".", "src", "broken.ts"].join("/")')),
  "plain.test.ts": expecting('"missing"'),
};

describe.each(INSTALLS)("%s: an import that finds no file (032-609)", SLOW, (install) => {
  it("is a read of every path that would resolve it, by the test that asked", async () => {
    const fx = await openFixture("basic", FILES, (root) => {
      const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(installed, join(root, "node_modules/vitest"));
      return createVitestAdapter({ root, observe: () => true });
    });
    const files = Object.keys(FILES).filter((path) => path.endsWith(".test.ts"));
    const report = await fx.adapter.run(
      files.map((path) => ref(path)),
      fx.runOptions(),
    );
    expect(report.results.map((r) => r.outcome)).toEqual(files.map(() => "pass"));
    const looked = (path: string) => {
      const seen = report.observed?.find((o) => o.testFile.path === path);
      return seen?.paths.filter((p) => p.startsWith("src/value")) ?? [];
    };
    for (const path of ["relative.test.ts", "url.test.ts", "root.test.ts", "through.test.ts"]) {
      expect.soft(looked(path), path).toContain("src/value.ts");
    }
    expect
      .soft(looked("absolute.test.ts"))
      .toEqual(expect.arrayContaining(["src/value", "src/value.ts", "src/value/index.ts"]));
    expect.soft(looked("plain.test.ts")).toEqual([]);
    // It is there, and failed for what it holds.
    expect.soft(looked("broken.test.ts")).toEqual([]);
    const broken = report.observed?.find((o) => o.testFile.path === "broken.test.ts");
    expect(broken?.paths.filter((p) => p.startsWith("src/broken.ts.")) ?? []).toEqual([]);
  });
});
