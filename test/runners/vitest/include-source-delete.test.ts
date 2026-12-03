import { describe, expect, it } from "vitest";
import { ALL_TEST_FILES, openFixture, paths, SLOW } from "./helpers.js";

/*
 * Row 011-486 (gh-348, spec 011 C14): a project with `includeSource` reads
 * a file that matches it to see whether it holds in-source tests. A deleted
 * one cannot be read: its delete must still drop the test-file listing,
 * so a test file deleted in the same batch leaves `testFiles()`.
 */

const INCLUDE_SOURCE = [
  'import { defineConfig } from "vitest/config";',
  'import { include } from "./vitest.shared.ts";',
  "",
  "export default defineConfig({",
  "  test: {",
  "    include,",
  '    includeSource: ["src/**/*.ts"],',
  '    setupFiles: ["test/setup.ts"],',
  '    globalSetup: ["test/global-setup.ts"],',
  "    testTimeout: 60_000,",
  "  },",
  "});",
  "",
].join("\n");

const IN_SOURCE = [
  "export const twice = (n: number) => n * 2;",
  "if (import.meta.vitest) {",
  "  const { it, expect } = import.meta.vitest;",
  '  it("doubles", () => expect(twice(2)).toBe(4));',
  "}",
  "",
].join("\n");

describe("vitest adapter: a deleted file under includeSource (row 011-486)", SLOW, () => {
  it("drops a test file deleted beside a source file", async () => {
    const fx = await openFixture("basic", { "vitest.config.ts": INCLUDE_SOURCE });
    expect(paths(await fx.adapter.testFiles())).toEqual(ALL_TEST_FILES);

    fx.remove("src/deep.ts");
    fx.remove("test/strings.test.ts");
    await fx.adapter.invalidate([
      { path: "src/deep.ts", kind: "delete" },
      { path: "test/strings.test.ts", kind: "delete" },
    ]);

    expect(paths(await fx.adapter.testFiles())).toEqual(
      ALL_TEST_FILES.filter((p) => p !== "test/strings.test.ts"),
    );
  });

  it("drops a deleted in-source test file", async () => {
    const fx = await openFixture("basic", {
      "vitest.config.ts": INCLUDE_SOURCE,
      "src/twice.ts": IN_SOURCE,
    });
    expect(paths(await fx.adapter.testFiles())).toEqual([...ALL_TEST_FILES, "src/twice.ts"].sort());

    fx.remove("src/twice.ts");
    await fx.adapter.invalidate([{ path: "src/twice.ts", kind: "delete" }]);

    expect(paths(await fx.adapter.testFiles())).toEqual(ALL_TEST_FILES);
  });
});
