import { rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-1005: a link in the project moves in a running instance. Vite names
 * a module by its real path, so nothing in its graph knows of the link. The
 * daemon reports each change of a link as an added path, for which the adapter
 * asks every import again.
 */
const value = (of: number) => `export const value = ${of};\n`;
const FILE = "test/moved.test.ts";

const FORMS: Record<string, string> = {
  "a static import": 'import { value } from "../lib/index.js";',
  "a computed import": 'const { value } = await import("../lib/" + ["index", "js"].join("."));',
  "an import through a module": 'import { value } from "../src/through.js";',
};

describe.each(Object.entries(FORMS))("a link that moves, behind %s", (_, line) => {
  it("leads the next run to the other folder", SLOW, async () => {
    const fx = await openFixture("basic", {
      "src/through.ts": 'export * from "../lib/index.js";\n',
      "src/v1/index.ts": value(1),
      "src/v2/index.ts": value(2),
      [FILE]: `import { expect, it } from "vitest";\n${line}\nit("holds", () => expect(value).toBe(1));\n`,
    });
    const lead = async (to: string) => {
      rmSync(join(fx.root, "lib"), { force: true });
      symlinkSync(to, join(fx.root, "lib"));
      await fx.adapter.invalidate([{ path: "lib", kind: "add" }]);
    };
    const run = async () =>
      (await fx.adapter.run([ref(FILE)], fx.runOptions())).results.map((r) => r.outcome);

    await lead("src/v1");
    expect(await run()).toEqual(["pass"]);
    await lead("src/v2");
    expect(await run()).toEqual(["fail"]);
    await lead("src/v1");
    expect(await run()).toEqual(["pass"]);
  });
});
