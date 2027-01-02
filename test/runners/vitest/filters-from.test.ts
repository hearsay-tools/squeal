import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, SLOW } from "./helpers.js";

/*
 * Row 032-899: `vitest run app/t/a.test.mjs` runs each file whose path from
 * `test.dir`, or else from the root, holds the filter's path from there. The
 * adapter says which folder that is, so that no answer names other files.
 */
const INCLUDE = 'include: ["**/t/*.test.mjs"]';
/**
 * An empty folder of its own (032-1401). Vitest takes a relative `test.dir` from
 * the folder that this process is in, so ".." was the parent of this repository,
 * and Vitest looked for tests in every worktree there.
 */
const OUTSIDE = mkdtempSync(join(realpathSync(tmpdir()), "sq-filters-from-"));
afterAll(() => rmSync(OUTSIDE, { recursive: true, force: true }));
const PASSES = 'import { it } from "vitest"; it("t", () => {});';
const CONFIGS: Readonly<Record<string, readonly [config: string, from: string | undefined]>> = {
  "no root": [`{ test: { ${INCLUDE} } }`, ""],
  root: [`{ root: "app", test: { ${INCLUDE} } }`, "app"],
  "test.root": [`{ test: { root: "./app", ${INCLUDE} } }`, "app"],
  "test.dir": [`{ test: { dir: "app", ${INCLUDE} } }`, "app"],
  "test.dir as a full path": [
    `{ test: { dir: import.meta.dirname + "/app/", ${INCLUDE} } }`,
    "app",
  ],
  "test.dir over root": [`{ root: "app", test: { dir: "app/x", ${INCLUDE} } }`, "app/x"],
  "test.dir outside the worktree": [
    `{ test: { dir: ${JSON.stringify(OUTSIDE)}, ${INCLUDE} } }`,
    undefined,
  ],
  "one project by its folder": [`{ test: { projects: ["app"] } }`, "app"],
};

describe.each(["vitest", "vitest-4.1"])("%s: where a filter is matched from", SLOW, (install) => {
  it.each(Object.entries(CONFIGS))("%s", async (_, [config, from]) => {
    const files = {
      "app/t/a.test.mjs": PASSES,
      "app/x/t/a.test.mjs": PASSES,
      "app/vitest.config.mjs": `export default { test: { name: "app", ${INCLUDE} } };`,
      "vitest.config.mjs": `export default ${config};`,
    };
    const { adapter } = await openFixture("bare", files, (root) => {
      mkdirSync(join(root, "node_modules"), { recursive: true });
      const at = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      symlinkSync(at, join(root, "node_modules/vitest"));
      return createVitestAdapter({ root });
    });
    expect((await adapter.environment()).map((e) => e.filtersFrom)).toEqual([from]);
  });
});
