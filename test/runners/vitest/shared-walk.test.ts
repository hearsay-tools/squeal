import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, SLOW } from "./helpers.js";

/*
 * Row 032-1082: the runner says which settings lead imports, so that the engine
 * can compare them in another worktree. Where it cannot say so, no walk is shared.
 */
async function walks(config: string, more: Record<string, string> = {}) {
  const fx = await openFixture("basic", {
    "vitest.config.ts": `import { join } from "node:path";\nimport { include } from "./vitest.shared.ts";\nconst d = import.meta.dirname;\nexport default { ${config} };\n`,
    ...more,
  });
  return { fx, walks: (await fx.adapter.environment())[0]?.walks };
}
const plugin = (name: string, more: string) =>
  `plugins: [{ name: "${name}", ${more} }], test: { include }`;

describe("vitest adapter: the settings that lead imports", SLOW, () => {
  it("gives them for a plain project, without a path of this worktree", async () => {
    const { fx, walks: w } = await walks("test: { include }");
    expect(w?.targets).toEqual([]);
    expect(w?.folders).toEqual(["public"]);
    expect(w?.settings).not.toContain(fx.root);
  });

  it.each(["vitest", "vitest-4.1"])("%s: Vite has one alias plugin of its own", async (install) => {
    const { adapter } = await openFixture(
      "bare",
      {
        "vitest.config.ts": 'export default { test: { include: ["*.test.mjs"] } };',
        "a.test.mjs": 'import { it } from "vitest"; it("a", () => {});',
      },
      (root) => {
        const from = join(import.meta.dirname, "../../../node_modules", install);
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(realpathSync(from), join(root, "node_modules/vitest"));
        return createVitestAdapter({ root });
      },
    );
    const said = JSON.parse((await adapter.environment())[0]?.walks?.settings ?? "[]");
    const lists = said.flatMap((s: { plugins?: string[] } | null) =>
      s?.plugins ? [s.plugins] : [],
    );
    expect(lists.length).toBeGreaterThan(1);
    for (const names of lists) expect(names.filter((n: string) => n === "alias")).toHaveLength(1);
  });

  it("names the files and folders of aliases, not those with a group", async () => {
    const { walks: w } = await walks(
      'resolve: { alias: [{ find: "@", replacement: join(d, "src") }, { find: /^one$/, replacement: join(d, "src/one.ts") }, { find: /^g-(.*)$/, replacement: join(d, "packages/$1/a.ts") }] }, test: { include }',
    );
    expect(w?.targets).toEqual(["src", "src/one.ts"]);
    expect(w?.settings).toContain("packages/$1/a.ts");
  });

  it.each([
    ["only gives settings", "config: () => ({})"],
    ["adds a reporter", "configureVitest: () => {}"],
    ["changes a page", "transformIndexHtml: (html) => html"],
    ["marks a build", 'apply: "build", generateBundle() {}'],
  ])("allows a plugin that %s", async (_, more) => {
    expect((await walks(plugin("mine", more))).walks).toBeDefined();
  });

  const react = (version: string) => ({
    "node_modules/@vitejs/plugin-react/package.json": `{ "name": "@vitejs/plugin-react", "version": "${version}", "exports": "./index.js" }`,
    "node_modules/@vitejs/plugin-react/index.js": "",
  });
  it.each([
    ["shares with 6", "6.0.3", "vite:react-babel", "options() {}", true],
    ["walks with another hook", "6.0.3", "vite:react-babel", "options() {}, transform() {}", false],
    ["walks with another major version", "5.1.0", "vite:react-babel", "options() {}", false],
    ["walks with another name", "6.0.3", "mine", "options() {}", false],
  ])("the Babel plugin of React: %s", async (_, version, name, hooks, shared) => {
    const { walks: w } = await walks(plugin(name, hooks), react(version));
    expect(w !== undefined).toBe(shared);
  });
  it("walks where the Babel plugin of React is of no known package", async () => {
    const { walks: w } = await walks(plugin("vite:react-babel", "options() {}"));
    expect(w).toBeUndefined();
  });

  it("compares the settings as a plugin of Vitest leaves them", async () => {
    const { walks: w } = await walks(
      plugin(
        "mine",
        'configureVitest: ({ project }) => { project.vite.config.resolve.alias.push({ find: "late", replacement: join(d, "src/late.ts") }); }',
      ),
    );
    expect(w?.targets).toEqual(["src/late.ts"]);
  });

  it.each([
    ["a plugin that resolves", plugin("mine", "resolveId: () => null")],
    ["one with the name of a kind that Vite has", plugin("vite:mine", "resolveId: () => null")],
    ["one with the name of Rollup's alias plugin", plugin("alias", "resolveId: () => null")],
    ["one with the name of another of Vite", plugin("vite:define", "resolveId: () => null")],
    ["one with the name of one of Vitest", plugin("vitest:mocks", "resolveId: () => null")],
    [
      "no alias plugin of Vite in its place",
      plugin(
        "mine",
        'configResolved: (c) => { c.plugins.splice(c.plugins.findIndex((p) => p.name === "alias"), 1); }',
      ),
    ],
    ["a plugin that loads", plugin("mine", "load: () => null")],
    ["a plugin that transforms", plugin("mine", "transform: () => null")],
    ["a plugin with a hook not known here", plugin("mine", "applyToEnvironment: () => true")],
    ["paths of a tsconfig", "resolve: { tsconfigPaths: true }, test: { include }"],
    ["links kept as they are", "resolve: { preserveSymlinks: true }, test: { include }"],
    ["a public folder out of the worktree", 'publicDir: "/elsewhere/public", test: { include }'],
    ["longer extensions", 'resolve: { extensions: [".web.ts", ".ts"] }, test: { include }'],
    [
      "an alias out of the worktree",
      'resolve: { alias: { out: "/elsewhere/a.ts" } }, test: { include }',
    ],
    [
      "an alias with a resolver of its own",
      'resolve: { alias: [{ find: "x", replacement: "y", customResolver: () => null }] }, test: { include }',
    ],
  ])("gives none with %s", async (_, config) => {
    expect((await walks(config)).walks).toBeUndefined();
  });
});

describe("vitest adapter: a walk that no other worktree may take over", SLOW, () => {
  it.each([
    ["a plain one", 'import "./near.ts";\n', undefined],
    ["a glob", 'const all = import.meta.glob("./*.ts");\nvoid all;\n', true],
    ["a # import that leads nowhere", 'import("#gone").catch(() => 0);\n', true],
  ])("%s", async (_, source, own) => {
    const { fx } = await walks('test: { include: ["own/**/*.test.ts"] }', {
      "own/near.ts": "export const n = 1;\n",
      "own/a.test.ts": `import { it } from "vitest";\n${source}it("a", () => {});\n`,
    });
    const walk = await fx.adapter.closure({ project: "", path: "own/a.test.ts" });
    expect(walk.ownWalk).toBe(own);
  });
});
