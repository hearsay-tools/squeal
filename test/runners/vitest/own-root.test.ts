import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { compare } from "../../../src/core/fs/compare.js";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import { VitestAdapter } from "../../../src/runners/vitest/adapter.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { loadVitest, type VitestNode } from "../../../src/runners/vitest/load.js";
import {
  type FixtureProject,
  openFixture,
  outcomes,
  ref,
  SLOW,
  withVitestTraits,
} from "./helpers.js";

/*
 * Row 032-898: a config that sets `root` or `test.root`. Squeal passed the
 * worktree as Vitest's `root` option, which wins over the config, so no test
 * of such a project was ever listed.
 */
type Files = Readonly<Record<string, string>>;

const PASSES = 'import { it } from "vitest"; it("t", () => {});';
const INCLUDE = 'include: ["t/**/*.test.mjs"]';
/** `app/t/a.test.mjs` passes only where `/value.txt` and its snapshot are found from `app`. */
const APP: Files = {
  "app/value.txt": "1",
  "app/t/a.test.mjs": [
    'import { expect, it } from "vitest";',
    'import value from "/value.txt?raw";',
    'it("t", () => { expect(value).toBe("1"); expect({ a: 1 }).toMatchSnapshot(); });',
    "",
  ].join("\n"),
  "app/t/__snapshots__/a.test.mjs.snap":
    '// Vitest Snapshot v1, https://vitest.dev/guide/snapshot.html\n\nexports[`t 1`] = `\n{\n  "a": 1,\n}\n`;\n',
};
const setsRoot = (body: string): string =>
  `export default { plugins: [{ name: "user", ${body} }], test: { ${INCLUDE} } };`;

/** Each config makes `app` the root, as `vitest run` beside it does. */
const ROOTED: Files = {
  root: `export default { root: "app", test: { ${INCLUDE} } };`,
  "test.root": `export default { test: { root: "./app", ${INCLUDE} } };`,
  "test.root over root": `export default { root: "t", test: { root: "app", ${INCLUDE} } };`,
  "an absolute root": `export default { root: import.meta.dirname + "/app", test: { ${INCLUDE} } };`,
  "a function": `export default () => ({ root: "app", test: { ${INCLUDE} } });`,
  "an async function": `export default async () => ({ test: { root: "app", ${INCLUDE} } });`,
  "a promise": `export default Promise.resolve({ root: "app", test: { ${INCLUDE} } });`,
  "a plugin": setsRoot(
    'enforce: "pre", config: { order: "pre", handler: () => ({ root: "app" }) }',
  ),
};

const OWN: Files = {
  "p1/vitest.config.mjs": 'export default { test: { name: "p1" } };',
  "p1/a.test.mjs": PASSES,
  "t/a.test.mjs": PASSES,
};
const inline = (project: string) =>
  `export default { test: { projects: [${project}], ${INCLUDE} } };`;

/** No config here makes a folder of the worktree the root: each keeps its files and environment to the byte. */
const PLAIN: Readonly<Record<string, Files>> = {
  "no root": { ...OWN, "vitest.config.ts": `export default { test: { ${INCLUDE} } };` },
  "an empty config": { ...OWN, "vitest.config.ts": "export default {};" },
  "a vite config": { ...OWN, "vite.config.mjs": `export default { test: { ${INCLUDE} } };` },
  "no config file": OWN,
  "a root outside the worktree": {
    ...OWN,
    "vitest.config.ts": `export default { root: "..", test: { ${INCLUDE} } };`,
  },
  "a root of .": {
    ...OWN,
    "vitest.config.ts": `export default { root: ".", test: { ${INCLUDE} } };`,
  },
  "projects by folder": { ...OWN, "vitest.config.ts": inline('"p1"') },
  "projects inline": {
    ...OWN,
    "vitest.config.ts": inline(`{ test: { name: "in", ${INCLUDE} } }`),
  },
  "projects with extends": {
    ...OWN,
    "vitest.config.ts": inline(
      '{ extends: true, test: { name: "shared" } }, { extends: true, define: { A: "1" }, test: { name: "own" } }',
    ),
  },
  "a project with its own root": {
    ...OWN,
    "vitest.config.ts": inline(
      '{ extends: true, root: "p1", test: { name: "in", include: ["*.test.mjs"] } }',
    ),
  },
};

/** `files` alone in a worktree, on the Vitest installed as `install`. */
const opened = (install: string, files: Files, adapterOf = createVitestAdapter) =>
  openFixture("bare", files, (root) => {
    mkdirSync(join(root, "node_modules"), { recursive: true });
    const from = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
    symlinkSync(from, join(root, "node_modules/vitest"));
    return adapterOf({ root });
  });

/** The adapter as it was: the worktree as Vitest's `root` option. */
async function forced({ root }: { root: string }) {
  const node = await loadVitest(root);
  const createVitest: VitestNode["createVitest"] = (...args: unknown[]) => {
    const { config: _, ...options } = args[1] as { config?: unknown };
    return node.createVitest("test", { ...options, root });
  };
  const adapter = new VitestAdapter(new WorktreePaths(root), { ...node, createVitest });
  await adapter.open();
  return Object.assign(withVitestTraits(adapter), { widthValues: () => null });
}

/** The environments in full. Projects load their configs side by side, so `imports` has no order. */
async function text({ adapter }: FixtureProject): Promise<string> {
  const environments = await adapter.environment();
  return JSON.stringify(
    environments.map((e) => ({
      ...e,
      imports: [...(e.imports ?? [])].sort((a, b) => compare(a.path, b.path)),
      // The plugin that sets the root here: the adapter before it had none.
      walks: e.walks && {
        ...e.walks,
        settings: e.walks.settings.replaceAll('"squeal:root",', ""),
      },
    })),
  );
}

describe.each(["vitest", "vitest-4.1"])(
  "%s: a config's own root (row 032-898)",
  SLOW,
  (install) => {
    it.each(Object.entries(ROOTED))("runs its tests: %s", async (_, config) => {
      const fx = await opened(install, { ...APP, "vitest.config.ts": config });
      const listed = await fx.adapter.testFiles();
      expect(listed).toEqual([ref("app/t/a.test.mjs")]);
      expect(outcomes(await fx.adapter.run(listed, fx.runOptions()))).toEqual(["pass"]);
      expect((await fx.adapter.closure(ref("app/t/a.test.mjs"))).paths).toContain("app/value.txt");
    });

    it("keeps the worktree for a test.root outside it, as for a root", async () => {
      const config = `export default { test: { root: "..", ${INCLUDE} } };`;
      const fx = await opened(install, { ...OWN, "vitest.config.ts": config });
      expect(await fx.adapter.testFiles()).toEqual([ref("t/a.test.mjs")]);
    });

    it.each(Object.entries(PLAIN))("changes no environment: %s", async (_, files) => {
      const now = await opened(install, files);
      const before = await opened(install, files, forced);
      expect(await now.adapter.testFiles()).toEqual(await before.adapter.testFiles());
      const environment = await text(now);
      expect(environment).toContain("resolvedConfig");
      expect(environment).toBe(await text(before));
    });
  },
);
