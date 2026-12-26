import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-771: a new file takes an import over that a virtual module makes, or
 * a file that only the module reaches. The closure ended at the module, so the
 * test kept its result, also after a restart.
 */
const which = (value: string) => `export const which = "${value}";\n`;
const reads = (value: string) => `import { expect, it } from "vitest";
import { which } from "virtual:hub";
it("reads", () => expect(which).toBe("${value}"));
`;
/** `picked` leads to `near/picked.ts` once that is there. */
const config = (code: string) => `import { existsSync } from "node:fs";
const at = import.meta.dirname;
export default {
  resolve: { tsconfigPaths: true, alias: { "@": at + "/src" } },
  test: { include: ["test/*.test.ts"] },
  plugins: [{
    name: "own",
    enforce: "pre",
    resolveId(id) {
      if (id.startsWith("virtual:")) return "\\0" + id;
      if (id === "flagged") return at + "/src/" + (existsSync(at + "/flag.txt") ? "thing" : "other") + ".ts";
      if (id === "picked") return at + (existsSync(at + "/near/picked.ts") ? "/near" : "/src") + "/picked.ts";
    },
    load: (id) => ({ "\\0virtual:hub": ${JSON.stringify(code)}, "\\0virtual:next": 'export { which } from "@/thing";' })[id],
  }],
};
`;
const from = (specifier: string) => `export { which } from "${specifier}";`;

interface Case {
  /** What the virtual module holds, and the file it imports, if one is between. */
  readonly code: string;
  readonly between?: string;
  readonly old: string;
  readonly fresh: string;
}
const CASES: Record<string, Case> = {
  "an extension that comes first": {
    code: from("@/thing"),
    old: "src/thing.ts",
    fresh: "src/thing.js",
  },
  "a file beside a folder's index": {
    code: from("@/thing"),
    old: "src/thing/index.ts",
    fresh: "src/thing.ts",
  },
  "an extension, behind a second virtual module": {
    code: from("virtual:next"),
    old: "src/thing.ts",
    fresh: "src/thing.js",
  },
  "what a plugin looks for": {
    code: from("picked"),
    old: "src/picked.ts",
    fresh: "near/picked.ts",
  },
  "an import of a file behind the module": {
    code: from("/src/between.ts"),
    between: from("@/thing"),
    old: "src/thing.ts",
    fresh: "src/thing.js",
  },
  "a mapping's first target, behind the module": {
    code: from("/src/between.ts"),
    between: from("#two"),
    old: "src/two.ts",
    fresh: "near/two.ts",
  },
};
const files = ({ code, between, old }: Case) => ({
  "vitest.config.ts": config(code),
  "tsconfig.json":
    '{ "compilerOptions": { "paths": { "#two": ["./near/two.ts", "./src/two.ts"] } } }',
  "test/hub.test.ts": reads("old"),
  [old]: which("old"),
  ...(between === undefined ? {} : { "src/between.ts": between }),
});
const TEST = ref("test/hub.test.ts");

describe("a new file that takes over an import behind a virtual module (032-771)", SLOW, () => {
  it.each(Object.entries(CASES))("%s", async (_, c) => {
    const fx = await openFixture("basic", files(c));
    const outcomes = async () =>
      (await fx.adapter.run([TEST], fx.runOptions())).results.map((r) => r.outcome);
    const walk = async () => (await fx.adapter.closure(TEST)).paths;
    expect(await walk()).toContain(c.old);
    expect(await outcomes()).toEqual(["pass"]);

    for (let round = 0; round < 2; round++) {
      fx.write(c.fresh, which("new"));
      await fx.adapter.invalidate([{ path: c.fresh, kind: "add" }]);
      expect(await walk()).toContain(c.fresh);
      expect(await outcomes()).toEqual(["fail"]);

      fx.remove(c.fresh);
      await fx.adapter.invalidate([{ path: c.fresh, kind: "delete" }]);
      expect(await walk()).not.toContain(c.fresh);
      expect(await outcomes()).toEqual(["pass"]);
    }
  });

  it("a deleted file gives an import of the module back", async () => {
    const c = { code: from("flagged"), old: "src/thing.ts", fresh: "" };
    const fx = await openFixture("basic", {
      ...files(c),
      "src/other.ts": which("new"),
      "flag.txt": "",
    });
    const outcomes = async () =>
      (await fx.adapter.run([TEST], fx.runOptions())).results.map((r) => r.outcome);
    expect(await outcomes()).toEqual(["pass"]);

    fx.remove("flag.txt");
    await fx.adapter.invalidate([{ path: "flag.txt", kind: "delete" }]);
    expect((await fx.adapter.closure(TEST)).paths).toContain("src/other.ts");
    expect(await outcomes()).toEqual(["fail"]);
  });

  it("a missing file, behind a file that only the module reaches", async () => {
    const c = { code: from("/src/between.ts"), between: from("@/thing"), old: "src/other.ts" };
    const fx = await openFixture("basic", files({ ...c, fresh: "" }));
    // As a missing import of the test's own: each path that would resolve it.
    expect((await fx.adapter.closure(TEST)).packages).toBeDefined();
    fx.write("src/thing.ts", which("old"));
    await fx.adapter.invalidate([{ path: "src/thing.ts", kind: "add" }]);
    expect((await fx.adapter.closure(TEST)).paths).toContain("src/thing.ts");
  });

  // A module of generated routes would bring the whole project into each test.
  it("a dynamic import is no part of the closure, and what could take it over is looked at", async () => {
    const code =
      'export const { which } = await import("@/thing"); export const more = () => import("@/more");';
    const fx = await openFixture(
      "basic",
      { ...files({ code, old: "src/thing.ts", fresh: "" }), "src/more.ts": which("more") },
      (root) => createVitestAdapter({ root, observe: () => true }),
    );
    await sleep(60);
    expect((await fx.adapter.closure(TEST)).paths.filter((p) => p.startsWith("src/"))).toEqual([]);
    const report = await fx.adapter.run([TEST], fx.runOptions());
    expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
    const seen = report.observed?.find((o) => o.testFile.path === TEST.path)?.paths ?? [];
    expect(seen).toEqual(expect.arrayContaining(["src/thing.js", "src/thing.mjs"]));
    // Never loaded.
    expect(seen.filter((path) => path.startsWith("src/more"))).toEqual([]);
  });
});
