import { describe, expect, it } from "vitest";
import { resolutionBases, resolutionCandidates } from "../../../src/runners/vitest/graph.js";
import { all, openFixture, outcomes, paths, readsTest, ref, SLOW } from "./helpers.js";

describe("resolutionBases", () => {
  const extensions = [".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];

  it("inverts resolutionCandidates: extension, index and TypeScript twin", () => {
    expect(resolutionBases("/r/src/util.ts", extensions)).toEqual([
      "/r/src/util.ts",
      "/r/src/util",
      "/r/src/util.js",
    ]);
    expect(resolutionBases("/r/src/pkg/index.tsx", extensions)).toEqual([
      "/r/src/pkg/index.tsx",
      "/r/src/pkg/index",
      "/r/src/pkg",
      "/r/src/pkg/index.js",
      "/r/src/pkg/index.jsx",
    ]);
    expect(resolutionBases("/r/README", extensions)).toEqual(["/r/README"]);
    for (const path of ["/r/src/util.ts", "/r/src/pkg/index.tsx", "/r/a.mts", "/r/b.json"]) {
      for (const base of resolutionBases(path, extensions)) {
        expect(resolutionCandidates(base, extensions)).toContain(path);
      }
    }
  });

  // Row 032-700.
  it("takes off every configured extension that the name ends with", () => {
    const web = [".web.mjs", ".mjs", ".web.ts", ".ts"];
    expect(resolutionBases("/r/src/foo.web.mjs", web)).toEqual([
      "/r/src/foo.web.mjs",
      "/r/src/foo",
      "/r/src/foo.web",
    ]);
    expect(resolutionBases("/r/src/pkg/index.web.mjs", web)).toContain("/r/src/pkg");
    // The name is not the extension alone, and the folder's name does not count.
    expect(resolutionBases("/r/src/.web.mjs", web)).toEqual(["/r/src/.web.mjs", "/r/src/.web"]);
    expect(resolutionBases("/r/a.web/b.mjs", web)).toEqual(["/r/a.web/b.mjs", "/r/a.web/b"]);
    for (const path of ["/r/src/foo.web.mjs", "/r/src/pkg/index.web.ts"]) {
      for (const base of resolutionBases(path, web)) {
        expect(resolutionCandidates(base, web)).toContain(path);
      }
    }
  });

  it("means no more by a usual name than before", () => {
    for (const name of ["foo.d.ts", "foo.test.ts", "foo.config.js", "foo.min.js"]) {
      const path = `/r/src/${name}`;
      const cut = path.lastIndexOf(".");
      const twin = name.endsWith(".ts") ? [`${path.slice(0, cut)}.js`] : [];
      expect(resolutionBases(path, extensions)).toEqual([path, path.slice(0, cut), ...twin]);
    }
  });
});

/*
 * Lessons, defect 11: an add or delete invalidates only the transforms it can
 * change (spec 001 D4), never every cached transform. One test per case the
 * full invalidation covered, and one that the rest stays cached.
 */
describe("vitest adapter: targeted invalidation on add and delete", SLOW, () => {
  it("a missing import target appears: the importer resolves it", async () => {
    const fx = await openFixture();
    fx.write("src/uses-later.ts", 'export { which } from "./later";\n');
    fx.write("src/uses-pkg.ts", 'export { which } from "./pkg";\n');
    fx.write("test/later.test.ts", readsTest("../src/uses-later.ts", "later"));
    fx.write("test/pkg.test.ts", readsTest("../src/uses-pkg.ts", "pkg"));
    await fx.adapter.invalidate([
      { path: "src/uses-later.ts", kind: "add" },
      { path: "src/uses-pkg.ts", kind: "add" },
      { path: "test/later.test.ts", kind: "add" },
      { path: "test/pkg.test.ts", kind: "add" },
    ]);
    const tests = [ref("test/later.test.ts"), ref("test/pkg.test.ts")];
    const before = await fx.adapter.run(tests, fx.runOptions());
    expect(before.fileErrors).toHaveLength(2);

    // `./later` resolves through an extension, `./pkg` through `index`.
    fx.write("src/later.ts", 'export const which = "later";\n');
    fx.write("src/pkg/index.ts", 'export const which = "pkg";\n');
    await fx.adapter.invalidate([
      { path: "src/later.ts", kind: "add" },
      { path: "src/pkg/index.ts", kind: "add" },
    ]);

    expect(paths(await fx.adapter.affected(["src/later.ts"]))).toEqual(["test/later.test.ts"]);
    expect(paths(await fx.adapter.affected(["src/pkg/index.ts"]))).toEqual(["test/pkg.test.ts"]);
    const after = await fx.adapter.run(tests, fx.runOptions());
    expect(after.fileErrors).toEqual([]);
    expect(outcomes(after)).toEqual(["pass", "pass"]);
  });

  it("a resolved target is deleted: the importer resolves the next candidate", async () => {
    const fx = await openFixture();
    fx.write("src/util.ts", 'export const which = "file";\n');
    fx.write("src/util/index.ts", 'export const which = "index";\n');
    fx.write("src/uses-util.ts", 'export { which } from "./util";\n');
    fx.write("test/util.test.ts", readsTest("../src/uses-util.ts", "index"));
    await fx.adapter.invalidate(
      ["src/util.ts", "src/util/index.ts", "src/uses-util.ts", "test/util.test.ts"].map((path) => ({
        path,
        kind: "add" as const,
      })),
    );
    const test = [ref("test/util.test.ts")];
    expect(outcomes(await fx.adapter.run(test, fx.runOptions()))).toEqual(["fail"]);

    fx.remove("src/util.ts");
    await fx.adapter.invalidate([{ path: "src/util.ts", kind: "delete" }]);

    expect(paths(await fx.adapter.affected(["src/util/index.ts"]))).toEqual(["test/util.test.ts"]);
    expect(outcomes(await fx.adapter.run(test, fx.runOptions()))).toEqual(["pass"]);
  });

  it("a new file shadows a resolved one: the importer resolves the new file", async () => {
    const fx = await openFixture();
    fx.write("src/util/index.ts", 'export const which = "index";\n');
    fx.write("src/uses-util.ts", 'export { which } from "./util";\n');
    fx.write("test/util.test.ts", readsTest("../src/uses-util.ts", "file"));
    await fx.adapter.invalidate(
      ["src/util/index.ts", "src/uses-util.ts", "test/util.test.ts"].map((path) => ({
        path,
        kind: "add" as const,
      })),
    );
    const test = [ref("test/util.test.ts")];
    expect(outcomes(await fx.adapter.run(test, fx.runOptions()))).toEqual(["fail"]);

    fx.write("src/util.ts", 'export const which = "file";\n');
    await fx.adapter.invalidate([{ path: "src/util.ts", kind: "add" }]);

    expect(paths(await fx.adapter.affected(["src/util.ts"]))).toEqual(["test/util.test.ts"]);
    expect(all(await fx.adapter.affected(["src/util/index.ts"]))).toEqual([]);
    expect(outcomes(await fx.adapter.run(test, fx.runOptions()))).toEqual(["pass"]);
  });

  // Row 032-700: `./part` means `part.web.ts` before `part.ts`.
  it("a file with a longer extension comes, goes and gets another name", async () => {
    const config = [
      'import { defineConfig } from "vitest/config";',
      'import { include } from "./vitest.shared.ts";',
      'export default defineConfig({ resolve: { extensions: [".web.ts", ".ts", ".js"] }, test: { include } });',
      "",
    ].join("\n");
    const which = (name: string) => `export const which = "${name}";\n`;
    const fx = await openFixture("basic", {
      "vitest.config.ts": config,
      "src/part.ts": which("part"),
      "src/uses-part.ts": 'export { which } from "./part";\n',
      "test/part.test.ts": readsTest("../src/uses-part.ts", "web"),
      // Only the longer name is there, and then nothing.
      "src/only.web.ts": which("web"),
      "src/uses-only.ts": 'export { which } from "./only";\n',
      "test/only.test.ts": readsTest("../src/uses-only.ts", "web"),
    });
    const part = [ref("test/part.test.ts")];
    const only = [ref("test/only.test.ts")];
    const outcome = async (test: typeof part) =>
      outcomes(await fx.adapter.run(test, fx.runOptions()));
    expect(await outcome(part)).toEqual(["fail"]);
    expect(await outcome(only)).toEqual(["pass"]);

    fx.write("src/part.web.ts", which("web"));
    await fx.adapter.invalidate([{ path: "src/part.web.ts", kind: "add" }]);
    expect(paths(await fx.adapter.affected(["src/part.web.ts"]))).toEqual(["test/part.test.ts"]);
    expect(all(await fx.adapter.affected(["src/part.ts"]))).toEqual([]);
    expect(await outcome(part)).toEqual(["pass"]);

    fx.remove("src/part.web.ts");
    fx.write("src/other.web.ts", which("web"));
    await fx.adapter.invalidate([
      { path: "src/part.web.ts", kind: "delete" },
      { path: "src/other.web.ts", kind: "add" },
    ]);
    expect(paths(await fx.adapter.affected(["src/part.ts"]))).toEqual(["test/part.test.ts"]);
    expect(all(await fx.adapter.affected(["src/other.web.ts"]))).toEqual([]);
    expect(await outcome(part)).toEqual(["fail"]);

    fx.remove("src/only.web.ts");
    await fx.adapter.invalidate([{ path: "src/only.web.ts", kind: "delete" }]);
    expect(paths(await fx.adapter.affected(["src/only.web.ts"]))).toEqual(["test/only.test.ts"]);
    expect((await fx.adapter.run(only, fx.runOptions())).fileErrors).toHaveLength(1);
  });

  it("an unrelated add or delete leaves every other transform cached", async () => {
    // Logs each transform of `src/math.ts`. Task 001-146: an edit on disk the
    // adapter was not told of no longer proves a transform stayed cached; the
    // adapter re-reads a file whose bytes moved since Vite read them.
    const fx = await openFixture("basic", { "vitest.config.ts": countingConfig("src/math.ts") });
    const transforms = () => fx.read(TRANSFORMS).length;
    expect(paths(await fx.adapter.affected(["src/strings.ts"]))).toEqual(["test/strings.test.ts"]);
    const before = transforms();
    expect(before).toBeGreaterThan(0);

    fx.write("src/unrelated.ts", "export const unrelated = 1;\n");
    await fx.adapter.invalidate([{ path: "src/unrelated.ts", kind: "add" }]);
    fx.remove("src/unrelated.ts");
    await fx.adapter.invalidate([{ path: "src/unrelated.ts", kind: "delete" }]);
    expect(paths(await fx.adapter.affected(["src/strings.ts"]))).toEqual(["test/strings.test.ts"]);
    expect(transforms()).toBe(before);

    fx.write("src/math.ts", fx.read("src/math.ts").replace("\n", '\nimport "./strings.ts";\n'));
    await fx.adapter.invalidate([{ path: "src/math.ts", kind: "change" }]);
    expect(paths(await fx.adapter.affected(["src/strings.ts"]))).toEqual([
      "test/each.test.ts",
      "test/math.test.ts",
      "test/strings.test.ts",
    ]);
  });
});

const TRANSFORMS = "transforms.log";

/** The basic fixture's config, plus a plugin that appends a line to `TRANSFORMS` per transform of `path`. */
const countingConfig = (path: string) =>
  [
    'import { appendFileSync } from "node:fs";',
    'import { defineConfig } from "vitest/config";',
    'import { include } from "./vitest.shared.ts";',
    `const log = new URL(${JSON.stringify(`./${TRANSFORMS}`)}, import.meta.url);`,
    'appendFileSync(log, "");',
    "export default defineConfig({",
    "  plugins: [",
    "    {",
    '      name: "count-transforms",',
    "      transform(_code, id) {",
    `        if (id.endsWith(${JSON.stringify(`/${path}`)})) appendFileSync(log, "x");`,
    "      },",
    "    },",
    "  ],",
    "  test: {",
    "    include,",
    '    setupFiles: ["test/setup.ts"],',
    '    globalSetup: ["test/global-setup.ts"],',
    "    testTimeout: 60_000,",
    "  },",
    "});",
    "",
  ].join("\n");
