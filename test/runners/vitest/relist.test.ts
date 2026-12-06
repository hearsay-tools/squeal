import { describe, expect, it } from "vitest";
import { ALL_TEST_FILES, openFixture, paths, SLOW } from "./helpers.js";

/*
 * Row 011-493 (011 C4 and C14, amended 2026-12-06): `invalidate` reports
 * `relist` for a changed or touched path the project's test globs include,
 * and its excludes leave in, that its current listing lacks. The miss is
 * made as in `research/issue-161-live.md`: the file reaches the disk
 * without the add's invalidation, so the cached listing lacks it.
 */

const EXCLUDING = [
  'import { defineConfig } from "vitest/config";',
  'import { include } from "./vitest.shared.ts";',
  "",
  "export default defineConfig({",
  "  test: {",
  "    include,",
  '    exclude: ["test/skipped/**"],',
  '    setupFiles: ["test/setup.ts"],',
  '    globalSetup: ["test/global-setup.ts"],',
  "    testTimeout: 60_000,",
  "  },",
  "});",
  "",
].join("\n");

const BODY = 'import { it } from "vitest";\n\nit("is added", () => {});\n';

describe("vitest adapter: relist a test file the listing lacks (row 011-493)", SLOW, () => {
  it("asks for a listing at a change of a missed file, and the listing holds it", async () => {
    const fx = await openFixture("basic", { "vitest.config.ts": EXCLUDING });
    expect(paths(await fx.adapter.testFiles())).toEqual(ALL_TEST_FILES);

    fx.write("test/added.test.ts", BODY);
    expect(paths(await fx.adapter.testFiles())).toEqual(ALL_TEST_FILES); // the miss
    const result = await fx.adapter.invalidate([{ path: "test/added.test.ts", kind: "change" }]);

    expect(result).toEqual({ recreatedProjects: [], relist: true });
    expect(paths(await fx.adapter.testFiles())).toEqual(
      [...ALL_TEST_FILES, "test/added.test.ts"].sort(),
    );
  });

  it("asks for one at a touch of a missed file, as a named request sends", async () => {
    const fx = await openFixture("basic", { "vitest.config.ts": EXCLUDING });
    await fx.adapter.testFiles();
    fx.write("test/added.test.ts", BODY);

    const result = await fx.adapter.invalidate([{ path: "test/added.test.ts", kind: "touch" }]);

    expect(result).toEqual({ recreatedProjects: [], relist: true });
    expect(paths(await fx.adapter.testFiles())).toContain("test/added.test.ts");
  });

  it("asks for none for a listed test file, a source file or an excluded test file", async () => {
    const fx = await openFixture("basic", { "vitest.config.ts": EXCLUDING });
    await fx.adapter.testFiles();
    fx.write("test/skipped/excluded.test.ts", BODY);

    for (const kind of ["change", "touch"] as const) {
      const result = await fx.adapter.invalidate([
        { path: "test/math.test.ts", kind },
        { path: "src/math.ts", kind },
        { path: "test/skipped/excluded.test.ts", kind },
      ]);
      expect({ kind, result }).toEqual({ kind, result: { recreatedProjects: [] } });
    }
    expect(paths(await fx.adapter.testFiles())).toEqual(ALL_TEST_FILES);
  });
});
