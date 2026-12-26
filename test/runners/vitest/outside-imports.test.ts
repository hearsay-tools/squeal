import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-880: `sub` leads to a folder outside the project. Vite names a module there by its real
 * path, so a run tells of it by that, for the tests that load it alone.
 */

const INSTALLS = ["vitest", "vitest-4.1"];
const COMPUTED = 'const n = "x.mjs"; const { x } = await import(/* @vite-ignore */ "./sub/" + n);';

const test = (load: string) =>
  `import { expect, it } from "vitest"; ${load} it("works", () => { expect(x).toBe(1); });`;

const FILES = {
  "static.test.ts": test('import { x } from "./sub/x.mjs";'),
  "computed.test.ts": test(COMPUTED),
  "helper.ts": 'export { x } from "./sub/x.mjs";',
  "helper.test.ts": test('import { x } from "./helper";'),
  "later.ts": 'export { x } from "./sub/x.mjs";',
  "later.test.ts": test(
    'const n = "later.ts"; const { x } = await import(/* @vite-ignore */ "./" + n);',
  ),
  "plain.test.ts": test("const x = 1;"),
};
const TESTS = Object.keys(FILES).filter((path) => path.endsWith(".test.ts"));

describe.each(INSTALLS)("%s: a module from outside the project (032-880)", SLOW, (install) => {
  const loaded = async (options: string, observe: boolean, tests: readonly string[]) => {
    let outside = "";
    const config = `export default { server: { fs: { strict: false } }, test: { ${options} include: ["*.test.ts"] } };`;
    const files = { "vitest.config.ts": config, "setup.ts": 'import "./sub/setup.mjs";', ...FILES };
    const fx = await openFixture("basic", files, (root) => {
      const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(installed, join(root, "node_modules/vitest"));
      outside = realpathSync(mkdtempSync(join(tmpdir(), "squeal-outside-")));
      writeFileSync(join(outside, "x.mjs"), "export const x = 1;");
      writeFileSync(join(outside, "setup.mjs"), "");
      symlinkSync(outside, join(root, "sub"));
      return createVitestAdapter({ root, observe: () => observe });
    });
    onTestFinished(() => rmSync(outside, { recursive: true }));
    const runs = [];
    for (const only of [TESTS, tests]) {
      const report = await fx.adapter.run(
        only.map((path) => ref(path)),
        fx.runOptions(),
      );
      expect(report.results.map((r) => r.outcome)).toEqual(only.map(() => "pass"));
      const names = (report.observed ?? []).map((o) => [
        o.testFile.path,
        o.outside?.map((path) => path.slice(outside.length + 1)),
      ]);
      runs.push(Object.fromEntries(names.filter(([, files]) => files !== undefined)));
    }
    return runs;
  };
  const x = ["x.mjs"];

  it("is told by its real path, for the tests that load it alone", async () => {
    const all = {
      "static.test.ts": x,
      "computed.test.ts": x,
      "helper.test.ts": x,
      "later.test.ts": x,
    };
    const again = { "later.test.ts": x };
    const tests = ["later.test.ts", "plain.test.ts"];
    expect(await loaded("", true, tests)).toEqual([all, again]);
    expect(await loaded("", false, tests)).toEqual([all, again]);
    // Node loads it, not Vite.
    const native = "server: { deps: { external: [/x\\.mjs/] } },";
    expect(await loaded(native, false, tests)).toEqual([all, again]);
    expect(await loaded("isolate: false, fileParallelism: false,", true, tests)).toEqual([
      all,
      again,
    ]);
  });

  it("counts for every test when a setup file loads it", async () => {
    const setup = ["setup.mjs"];
    const [all, again] = await loaded('setupFiles: ["./setup.ts"],', true, ["plain.test.ts"]);
    expect(all["plain.test.ts"]).toEqual(setup);
    expect(all["static.test.ts"].sort()).toEqual([...setup, ...x]);
    expect(again).toEqual({ "plain.test.ts": setup });
  });
});
