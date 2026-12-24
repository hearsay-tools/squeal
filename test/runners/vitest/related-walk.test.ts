import { realpathSync, symlinkSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it, vi } from "vitest";
import type { TestSpecification, Vitest } from "vitest/node";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import { VitestAdapter } from "../../../src/runners/vitest/adapter.js";
import { loadVitest, type VitestNode } from "../../../src/runners/vitest/load.js";
import { relatedSpecifications } from "../../../src/runners/vitest/related.js";
import { type FixtureProject, openFixture, SLOW, withVitestTraits } from "./helpers.js";

/*
 * Row 032-580: the one walk of `related-walk.ts` in place of Vitest 4's walk per test file. Every
 * answer is compared with the original of the same Vitest, asked after ours. Vitest 5 walks once
 * itself; its answers are held to the same expectations. 4.0.18 and 4.1.0, which Squeal
 * cannot start (they have no `standalone()`), hold the same walk word for word.
 */

const INSTALLS = ["vitest-4.1", "vitest"];

const test = (...imports: string[]) =>
  ['import { expect, it } from "vitest";', ...imports, 'it("runs", () => expect(1).toBe(1));'].join(
    "\n",
  );

const FILES: Readonly<Record<string, string>> = {
  // Two projects list `test/shared.test.ts`, each with its own `@lib`.
  "vitest.config.ts": `
const project = (name, include, more = {}) => ({
  resolve: { alias: { "@lib": new URL("./lib-" + name, import.meta.url).pathname } },
  test: { name, include, ...more },
});
export default {
  test: {
    forceRerunTriggers: [new URL("./trigger.txt", import.meta.url).pathname],
    projects: [
      project("a", ["test/*.test.ts"], {
        setupFiles: ["test/setup.ts"],
        server: { deps: { inline: ["inlined"] } },
      }),
      project("b", ["test/shared.test.ts"]),
      // Its imports of \`src\` are outside its root: \`/@fs/\` in the transform.
      { root: "./app", test: { name: "app", include: ["*.test.ts"] } },
    ],
  },
};
`,
  "trigger.txt": "",
  "app/app.test.ts": test('import "./near.ts";', 'import "../src/mid.ts";'),
  "app/near.ts": "export {};\n",
  "lib-a/value.ts": "export const value = 1;\n",
  "lib-b/value.ts": "export const value = 2;\n",
  "test/shared.test.ts": test('import "@lib/value.ts";'),
  "test/setup.ts": 'import "../src/setup-dep.ts";\n',
  "src/setup-dep.ts": "export {};\n",
  "src/leaf.ts": "export const leaf = 1;\n",
  "src/mid.ts": 'export { leaf } from "./leaf.ts";\n',
  "src/top.ts": 'export { leaf } from "./mid.ts";\n',
  "test/deep.test.ts": test('import "../src/top.ts";'),
  "test/near.test.ts": test('import "../src/mid.ts";'),
  "src/ring-a.ts": 'import "./ring-b.ts";\nexport const a = 1;\n',
  "src/ring-b.ts": 'import "./ring-c.ts";\nexport const b = 1;\n',
  "src/ring-c.ts": 'import "./ring-a.ts";\nimport "./ring-leaf.ts";\nexport const c = 1;\n',
  "src/ring-leaf.ts": "export {};\n",
  "test/ring-a.test.ts": test('import "../src/ring-a.ts";'),
  "test/ring-c.test.ts": test('import "../src/ring-c.ts";'),
  // A helper that imports the test file back.
  "test/back.test.ts": test('import "./back.ts";', "export const mine = 1;"),
  "test/back.ts": 'export { mine } from "./back.test.ts";\n',
  "src/globbed/one.ts": "export default 1;\n",
  "test/glob.test.ts": test('export const all = import.meta.glob("../src/globbed/*.ts");'),
  "src/lazy.ts": 'export { leaf } from "./leaf.ts";\n',
  "test/lazy.test.ts": test('export const lazy = () => import("../src/lazy.ts");'),
  "test/raw.test.ts": test('import text from "../src/raw.txt?raw";', "export { text };"),
  "src/raw.txt": "raw\n",
  "node_modules/inlined/package.json":
    '{ "name": "inlined", "type": "module", "main": "index.js" }',
  "node_modules/inlined/index.js": "export const inlined = 1;\n",
  "node_modules/external/package.json":
    '{ "name": "external", "type": "module", "main": "index.js" }',
  "node_modules/external/index.js": "export const external = 1;\n",
  "packages/linked/package.json": '{ "name": "linked", "type": "module", "main": "index.ts" }',
  "packages/linked/index.ts": 'export { deep } from "./deep.ts";\n',
  "packages/linked/deep.ts": "export const deep = 1;\n",
  "test/packages.test.ts": test('import "inlined";', 'import "external";', 'import "linked";'),
  "src/nobody.ts": "export const nobody = 1;\n",
};

interface Private {
  filterTestsBySource(specs: TestSpecification[]): Promise<TestSpecification[]>;
  getTestDependencies?: unknown;
}
const internals = (vitest: Vitest) =>
  (vitest as unknown as { specifications: Private }).specifications;

interface Opened {
  readonly fx: FixtureProject;
  readonly vitest: Vitest;
}

async function open(
  install: string,
  files: Readonly<Record<string, string>> = {},
): Promise<Opened> {
  let vitest: Vitest | undefined;
  const fx = await openFixture("basic", { ...FILES, ...files }, async (root) => {
    symlinkSync("../packages/linked", join(root, "node_modules/linked"));
    const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
    symlinkSync(installed, join(root, "node_modules/vitest"));
    const real = await loadVitest(realpathSync(root));
    const node = {
      ...real,
      createVitest: async (...args: Parameters<VitestNode["createVitest"]>) => {
        vitest = await real.createVitest(...args);
        return vitest;
      },
    } as VitestNode;
    const adapter = new VitestAdapter(new WorktreePaths(realpathSync(root)), node);
    await adapter.open();
    return withVitestTraits(adapter);
  });
  if (vitest === undefined) throw new Error("no Vitest instance");
  return { fx, vitest };
}

const at = (o: Opened, path: string) => join(realpathSync(o.fx.root), path) as AbsolutePath;
const names = (o: Opened, specs: readonly TestSpecification[]) =>
  specs.map((s) => `${s.project.name} ${relative(realpathSync(o.fx.root), s.moduleId)}`);

/** The names a walk answers, or that it rejected and why. */
async function answer(o: Opened, walk: () => Promise<TestSpecification[]>): Promise<string[]> {
  try {
    return names(o, await walk());
  } catch (error) {
    return [`rejected: ${(error as Error).message.split("\n")[0]}`];
  }
}

/** Our answer and then the original's: the same test files in the same order. */
async function related(o: Opened, ...changed: string[]): Promise<string[]> {
  const specs = await o.vitest.globTestSpecifications();
  const paths = changed.map((path) => at(o, path));
  const ours = await answer(o, () => relatedSpecifications(o.vitest, specs, paths));
  o.vitest.config.related = [...paths];
  try {
    const original = await answer(o, () => internals(o.vitest).filterTestsBySource([...specs]));
    expect(ours).toEqual(original);
  } finally {
    delete o.vitest.config.related;
  }
  return ours.sort();
}

/** The adapter's own answer, after it heard of the change. */
async function edit(
  o: Opened,
  kind: "add" | "change" | "delete",
  path: string,
  content?: string,
): Promise<string[]> {
  if (content === undefined) o.fx.remove(path);
  else o.fx.write(path, content);
  await o.fx.adapter.invalidate([{ path: path as RelativePath, kind }]);
  const { direct, transitive } = await o.fx.adapter.affected([path as RelativePath]);
  return [...direct, ...transitive].map((ref) => `${ref.project} ${ref.path}`).sort();
}

const APP = "app app/app.test.ts";
const LEAF = [APP, "a test/deep.test.ts", "a test/lazy.test.ts", "a test/near.test.ts"].sort();
const RING = ["a test/ring-a.test.ts", "a test/ring-c.test.ts"];

describe.each(INSTALLS)("the related walk on %s", SLOW, (install) => {
  it("answers as Vitest's own walk, for every kind of import", async () => {
    const o = await open(install);
    expect(o.vitest.version).toMatch(install === "vitest" ? /^5\./ : /^4\.1\./);
    const all = names(o, await o.vitest.globTestSpecifications()).sort();
    expect(all).toHaveLength(16);

    expect(await related(o, "src/leaf.ts")).toEqual(LEAF);
    expect(await related(o, "src/top.ts")).toEqual(["a test/deep.test.ts"]);
    expect(await related(o, "test/deep.test.ts")).toEqual(["a test/deep.test.ts"]);
    // Two projects, one test file, another file behind the same specifier.
    expect(await related(o, "lib-a/value.ts")).toEqual(["a test/shared.test.ts"]);
    expect(await related(o, "lib-b/value.ts")).toEqual(["b test/shared.test.ts"]);
    expect(await related(o, "test/shared.test.ts")).toEqual([
      "a test/shared.test.ts",
      "b test/shared.test.ts",
    ]);
    for (const ring of ["src/ring-a.ts", "src/ring-b.ts", "src/ring-c.ts", "src/ring-leaf.ts"])
      expect(await related(o, ring)).toEqual(RING);
    expect(await related(o, "test/back.ts")).toEqual(["a test/back.test.ts"]);
    expect(await related(o, "test/back.test.ts")).toEqual(["a test/back.test.ts"]);
    expect(await related(o, "app/near.ts")).toEqual([APP]);
    expect(await related(o, "src/lazy.ts")).toEqual(["a test/lazy.test.ts"]);
    expect(await related(o, "packages/linked/deep.ts")).toEqual(["a test/packages.test.ts"]);
    expect(await related(o, "src/nobody.ts")).toEqual([]);
    expect(await related(o, "src/never-was.ts")).toEqual([]);
    // More than one changed file, one of them imported by nobody.
    expect(await related(o, "src/nobody.ts", "src/ring-b.ts", "src/leaf.ts")).toEqual(
      [...LEAF, ...RING].sort(),
    );
    // A path of Vitest's own `forceRerunTriggers`.
    expect((await related(o, "trigger.txt")).length).toBe(all.length);
    // What Vitest's own versions answer differently: only that ours is the same.
    for (const path of [
      "src/globbed/one.ts",
      "src/raw.txt",
      "test/setup.ts",
      "src/setup-dep.ts",
      "node_modules/inlined/index.js",
      "node_modules/external/index.js",
    ])
      await related(o, path);
  });

  it("answers from the graph after each edit, never from an older one", async () => {
    const o = await open(install);
    expect(await edit(o, "change", "src/leaf.ts", "export const leaf = 2;\n")).toEqual(LEAF);
    // An import that goes, and one that comes.
    await edit(o, "change", "src/mid.ts", "export const leaf = 1;\n");
    expect(await related(o, "src/leaf.ts")).toEqual(["a test/lazy.test.ts"]);
    await edit(o, "change", "test/near.test.ts", test('import "../src/nobody.ts";'));
    expect(await related(o, "src/nobody.ts")).toEqual(["a test/near.test.ts"]);
    expect(await related(o, "src/mid.ts")).toEqual([APP, "a test/deep.test.ts"].sort());
    // A new file that a glob names.
    const globbed = await edit(o, "add", "src/globbed/two.ts", "export default 2;\n");
    expect(globbed).toEqual(["a test/glob.test.ts"]);
    await related(o, "src/globbed/two.ts");
    // The setup file and what it imports reach the whole project, through the adapter.
    for (const path of ["test/setup.ts", "src/setup-dep.ts"]) {
      const affected = await edit(o, "change", path, `${FILES[path]}// edited\n`);
      expect(affected.filter((name) => name.startsWith("a "))).toHaveLength(14);
      expect(affected.filter((name) => name.startsWith("b "))).toEqual([]);
      await related(o, path);
    }
  });

  it("answers as Vitest's own walk for a file that is deleted or renamed", async () => {
    const o = await open(install);
    expect(await related(o, "src/ring-leaf.ts")).toEqual(RING);
    expect(await edit(o, "delete", "src/ring-leaf.ts")).toEqual(RING);
    await related(o, "src/ring-leaf.ts");
    // Renamed: the importer follows, then the old name is gone.
    expect(await edit(o, "add", "src/ring-new.ts", "export {};\n")).toEqual([]);
    const ring = 'import "./ring-a.ts";\nimport "./ring-new.ts";\nexport const c = 1;\n';
    expect(await edit(o, "change", "src/ring-c.ts", ring)).toEqual(RING);
    expect(await related(o, "src/ring-new.ts")).toEqual(RING);
    expect(await related(o, "src/ring-leaf.ts")).toEqual([]);
  });

  it("rejects as Vitest's own walk when a file fails to transform", async () => {
    const o = await open(install);
    // The adapter answers from its own walk instead.
    expect(await edit(o, "change", "src/ring-b.ts", "export const = ;\n")).toEqual(RING);
    expect(await related(o, "src/leaf.ts")).toEqual([expect.stringMatching(/^rejected: /)]);
    expect(await edit(o, "change", "src/ring-b.ts", FILES["src/ring-b.ts"])).toEqual(RING);
    expect(await related(o, "src/leaf.ts")).toEqual(LEAF);
  });

  it("rejects when a run ends during the walk (001-150)", async () => {
    const o = await open(install);
    const specs = await o.vitest.globTestSpecifications();
    const walk = relatedSpecifications(o.vitest, specs, [at(o, "src/leaf.ts")]);
    delete o.vitest.config.related;
    await expect(walk).rejects.toThrow("a run ended during the related walk");
  });
});

describe("one walk on Vitest 4", SLOW, () => {
  it("asks for each file once, however many test files reach it, and changes nothing in Vitest", async () => {
    const o = await open("vitest-4.1");
    const specs = await o.vitest.globTestSpecifications();
    await related(o, "src/leaf.ts");
    const { specifications } = o.vitest as unknown as { specifications: object };
    const own = Object.getOwnPropertyNames(specifications);
    const asked: string[] = [];
    for (const project of new Set(specs.map((spec) => spec.project))) {
      const { moduleGraph } = project.vite.environments.ssr;
      const real = moduleGraph.getModuleById.bind(moduleGraph);
      vi.spyOn(moduleGraph, "getModuleById").mockImplementation((id) => {
        asked.push(`${project.name} ${id}`);
        return real(id);
      });
    }
    const walk = () => relatedSpecifications(o.vitest, specs, [at(o, "src/leaf.ts")]);
    expect(names(o, await walk()).sort()).toEqual(LEAF);
    expect(asked.length).toBeGreaterThan(specs.length);
    expect(new Set(asked).size).toBe(asked.length);
    // The next walk asks again: nothing is kept from one to the next.
    const first = asked.splice(0).sort();
    await walk();
    expect(asked.sort()).toEqual(first);
    expect(Object.getOwnPropertyNames(specifications)).toEqual(own);
  });
});
