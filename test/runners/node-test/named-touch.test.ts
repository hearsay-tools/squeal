import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { NodeTestProject } from "../../../src/core/types/policy.js";
import { createNodeTestAdapter } from "../../../src/runners/node-test/adapter.js";

/*
 * Review 0.1.767 B2 on node:test (row 011-493, 011 C4 case 2 and C14): a
 * touch a named request sends (`InvalidatedPath.named`) wrote nothing, so it
 * rebuilds no graph and moves no closure, whatever it names; it lists again
 * only for a path the globs include that the listing lacks, and says so.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-node-test-named-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const PROJECT: NodeTestProject = {
  name: "unit",
  node: process.execPath,
  argv: [],
  env: {},
  include: ["test/*.test.mjs"],
};

function tree(files: Readonly<Record<string, string>>): string {
  const root = join(scratch, `${Object.keys(files).length}-${Math.random().toString(36).slice(2)}`);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const named = (path: string) => ({ path, kind: "touch", named: true }) as const;

describe("a named touch on node:test (review 0.1.767 B2)", () => {
  it("moves no closure for a read path, and lists an unlisted test file", async () => {
    const root = tree({
      "package.json": '{ "name": "demo", "type": "module" }\n',
      "src/a.mjs": "export const a = 1;\n",
      "src/b.mjs": "export const b = 2;\n",
      "test/a.test.mjs": 'import { a } from "../src/a.mjs";\nvoid a;\n',
    });
    const adapter = await createNodeTestAdapter(PROJECT, { root });
    try {
      const A = { project: "unit", path: "test/a.test.mjs" };
      const before = (await adapter.closure(A)).paths;
      expect(before).toContain("src/a.mjs");
      // An edit no invalidation told: only a graph rebuilt from disk would see it.
      writeFileSync(join(root, "src/a.mjs"), 'export { b as a } from "./b.mjs";\n');

      expect(await adapter.invalidate(["package.json", "src/a.mjs"].map(named))).toEqual({
        recreatedProjects: [],
      });
      expect((await adapter.closure(A)).paths).toEqual(before);

      writeFileSync(join(root, "test/added.test.mjs"), "export {};\n");
      expect(await adapter.invalidate([named("test/added.test.mjs")])).toEqual({
        recreatedProjects: [],
        relist: true,
      });
      expect((await adapter.testFiles()).map((f) => f.path)).toEqual([
        "test/a.test.mjs",
        "test/added.test.mjs",
      ]);
      expect((await adapter.closure(A)).paths).toEqual(before);
    } finally {
      await adapter.close();
    }
  });
});
