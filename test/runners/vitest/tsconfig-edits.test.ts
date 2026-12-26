import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, outcomes, ref, SLOW } from "./helpers.js";

/*
 * Row 032-614: Vite keeps what a tsconfig said, and each import that its
 * `paths` led, until it starts again.
 */

const aliases = (to: string) => `{ "compilerOptions": { "paths": { "~n": ["./${to}.ts"] } } }`;

/** `config` leads `~n` to `one.ts`. */
function project(install: string, config: string, files: Readonly<Record<string, string>>) {
  const all = {
    "vitest.config.ts": `export default { ${config} resolve: { tsconfigPaths: true }, test: { include: ["*.test.ts"] } };`,
    "one.ts": "export const n = 1;",
    "two.ts": "export const n = 2;",
    "a.test.ts":
      'import { expect, it } from "vitest"; import { n } from "~n"; it("is one", () => expect(n).toBe(1));',
    ...files,
  };
  return openFixture("basic", all, (root) => {
    const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
    mkdirSync(join(root, "node_modules"), { recursive: true });
    symlinkSync(installed, join(root, "node_modules/vitest"));
    return createVitestAdapter({ root });
  });
}

describe.each(["vitest", "vitest-4.1"])("%s: an edited tsconfig (032-614)", SLOW, (install) => {
  const file = ref("a.test.ts");

  it("leads its aliases elsewhere", async () => {
    const fx = await project(install, "", { "tsconfig.json": aliases("one") });
    const run = async () => outcomes(await fx.adapter.run([file], fx.runOptions()));
    expect(await run()).toEqual(["pass"]);
    expect((await fx.adapter.closure(file)).paths).toContain("one.ts");

    fx.write("tsconfig.json", aliases("two"));
    await fx.adapter.invalidate([{ path: "tsconfig.json", kind: "change" }]);

    expect((await fx.adapter.closure(file)).paths).toContain("two.ts");
    expect(await run()).toEqual(["fail"]);
  });

  it("that the configuration names, or its base, is a file of the environment", async () => {
    const base = `{ "extends": "./names.json" }`;
    const files = { "app.json": base, "names.json": aliases("one") };
    const fx = await project(install, `tsconfig: "./app.json",`, files);
    const inputs = async () => (await fx.adapter.environment()).flatMap((e) => e.files);
    expect(await inputs()).toEqual(expect.arrayContaining(["app.json", "names.json"]));

    fx.write("names.json", aliases("two"));
    await fx.adapter.invalidate([{ path: "names.json", kind: "change" }]);

    expect((await fx.adapter.closure(file)).paths).toContain("two.ts");
  });
});
