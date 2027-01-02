import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { NodeTestProject } from "../../../src/core/types/policy.js";
import { createNodeTestAdapter } from "../../../src/runners/node-test/adapter.js";
import { createNodeTestGraph } from "../../../src/runners/node-test/graph/index.js";

/*
 * Row 011-490 (spec 015 D11, spec 011 C3): node:test stores its closure's
 * walk as Vitest does, so a start's trust rule reads it. Each parsed module
 * of the static closure, the sha1 of the bytes read, its static and dynamic
 * worktree imports; a leaf has no entry of its own, an absent candidate is
 * in no entry. An incomplete closure gives no walk.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-node-test-imports-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let made = 0;
function project(files: Record<string, string>): string {
  const root = join(scratch, `p${made++}`);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const sha1 = (root: string, path: string) =>
  createHash("sha1")
    .update(readFileSync(join(root, path)))
    .digest("hex");

const FILES = {
  "package.json": '{ "type": "module" }\n',
  "test/a.test.mjs":
    'import { x } from "../src/x.mjs";\nimport data from "../src/data.json" with { type: "json" };\n' +
    'import { both } from "../src/both.mjs";\n' +
    'const d = await import("../src/d.mjs");\nconst again = await import("../src/both.mjs");\n' +
    'const gone = await import("../src/gone.mjs").catch(() => null);\n',
  "src/x.mjs": 'export { y } from "./y.mjs";\nexport const x = 1;\n',
  "src/y.mjs": "export const y = 2;\n",
  "src/d.mjs": "export const d = 3;\n",
  "src/both.mjs": "export const both = 4;\n",
  "src/data.json": '{ "n": 1 }\n',
};

describe("node-test graph: the walk of a test file's closure (row 011-490)", () => {
  it("names each parsed module with its sha1 and its static and dynamic imports", async () => {
    const root = project(FILES);
    const graph = await createNodeTestGraph({
      root,
      cwd: root,
      argv: [],
      testFiles: ["test/a.test.mjs"],
    });
    expect(graph.closure("test/a.test.mjs").paths).toContain("src/gone.mjs");
    expect(graph.imports("test/a.test.mjs")).toEqual([
      { path: "src/both.mjs", sha1: sha1(root, "src/both.mjs"), static: [], dynamic: [] },
      { path: "src/d.mjs", sha1: sha1(root, "src/d.mjs"), static: [], dynamic: [] },
      { path: "src/x.mjs", sha1: sha1(root, "src/x.mjs"), static: ["src/y.mjs"], dynamic: [] },
      { path: "src/y.mjs", sha1: sha1(root, "src/y.mjs"), static: [], dynamic: [] },
      {
        path: "test/a.test.mjs",
        sha1: sha1(root, "test/a.test.mjs"),
        // A target imported both ways is static; the absent candidate is in no entry.
        static: ["src/both.mjs", "src/data.json", "src/x.mjs"],
        dynamic: ["src/d.mjs"],
      },
    ]);
  });

  it("follows an edit: the new bytes' sha1 and the new edges", async () => {
    const root = project(FILES);
    const graph = await createNodeTestGraph({
      root,
      cwd: root,
      argv: [],
      testFiles: ["test/a.test.mjs"],
    });
    writeFileSync(join(root, "src/x.mjs"), "export const x = 1;\n");
    graph.invalidate([{ path: "src/x.mjs", kind: "change" }]);
    const x = graph.imports("test/a.test.mjs").find((entry) => entry.path === "src/x.mjs");
    expect(x).toEqual({
      path: "src/x.mjs",
      sha1: sha1(root, "src/x.mjs"),
      static: [],
      dynamic: [],
    });
    expect(graph.imports("test/a.test.mjs").map((entry) => entry.path)).not.toContain("src/y.mjs");
  });
});

describe("node-test adapter: a closure's walk (row 011-490)", () => {
  const nodeProject = (cwd: string): NodeTestProject => ({
    name: "nt",
    cwd,
    node: process.execPath,
    argv: [],
    env: {},
    include: ["test/*.test.mjs"],
  });
  const ref = { project: "nt", path: "test/a.test.mjs" };

  it("gives the walk with a complete static closure", async () => {
    const root = project(FILES);
    const adapter = await createNodeTestAdapter(nodeProject(root), { root, note: () => {} });
    const closure = await adapter.closure(ref);
    expect(closure.imports?.map((entry) => entry.path)).toEqual([
      "src/both.mjs",
      "src/d.mjs",
      "src/x.mjs",
      "src/y.mjs",
      "test/a.test.mjs",
    ]);
    await adapter.close();
  });

  it("gives none with an incomplete one: what its runs load is in no walk", async () => {
    const root = project({
      ...FILES,
      "test/a.test.mjs": 'const p = ["../src", "d.mjs"].join("/");\nawait import(p);\n',
    });
    const adapter = await createNodeTestAdapter(nodeProject(root), { root, note: () => {} });
    const closure = await adapter.closure(ref);
    expect(closure.paths).toContain("test/a.test.mjs");
    expect(closure.imports).toBeUndefined();
    await adapter.close();
  });

  // Row 032-1421: the delete walked the gone file once more and kept "imports nothing" for it.
  it.each([
    ["with the same imports", FILES["test/a.test.mjs"]],
    ["with another import", 'import "../src/late.mjs";\n'],
  ])("reads a test file that comes back at its path, %s", async (_, text) => {
    const test = "test/a.test.mjs";
    const root = project({ ...FILES, "test/b.test.mjs": "", "src/late.mjs": "" });
    const testFiles = [test, "test/b.test.mjs"];
    const graph = await createNodeTestGraph({ root, cwd: root, argv: [], testFiles });
    // As the adapter does it: the graph hears of the edit before the list moves.
    rmSync(join(root, test));
    graph.invalidate([{ path: test, kind: "delete" }]);
    graph.setTestFiles(["test/b.test.mjs"]);
    writeFileSync(join(root, test), text);
    graph.invalidate([{ path: test, kind: "add" }]);
    graph.setTestFiles(testFiles);

    const fresh = await createNodeTestGraph({ root, cwd: root, argv: [], testFiles });
    expect(graph.closure(test)).toEqual(fresh.closure(test));
    expect(graph.closure(test).paths.length).toBeGreaterThan(1);
    expect(graph.imports(test)).toEqual(fresh.imports(test));
  });

  it("reads an added file again that it read before the delete was told", async () => {
    const test = "test/a.test.mjs";
    const root = project({ ...FILES, "src/late.mjs": "" });
    const graph = await createNodeTestGraph({ root, cwd: root, argv: [], testFiles: [test] });
    // Back already, at other bytes than the ones that the add is about.
    writeFileSync(join(root, test), "");
    graph.invalidate([{ path: test, kind: "delete" }]);
    writeFileSync(join(root, test), 'import "../src/late.mjs";\n');
    graph.invalidate([{ path: test, kind: "add" }]);
    expect(graph.closure(test).paths).toContain("src/late.mjs");
  });
});
