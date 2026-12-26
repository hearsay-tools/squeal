import { describe, expect, it } from "vitest";
import { openFixture, SLOW } from "./helpers.js";

/*
 * Row 032-700: the environment of a project has a mark when an extension
 * that Vite adds to an import has several parts, at whatever level it is
 * given. No other project's environment has the field, so its keys stay.
 */
const WEB = 'resolve: { extensions: [".web.ts", ".ts", ".js"] }';
const LED = "resolve: { tsconfigPaths: true }";
const inline = (name: string, more = "") => `{ ${more}test: { name: "${name}", include } }`;

/** The projects whose environment has the mark, of all of them. */
async function marked(
  config: string,
  mark = "longerExtensions",
): Promise<[marked: string[], all: string[]]> {
  const fx = await openFixture("basic", {
    "vitest.config.ts": `import { include } from "./vitest.shared.ts";\nexport default { ${config} };\n`,
  });
  const configs = (await fx.adapter.environment()).map(
    (e) => [e.project, JSON.parse(e.resolvedConfig)] as const,
  );
  const having = configs.filter(([, c]) => Object.hasOwn(c, mark));
  for (const [, c] of having) expect(c[mark]).toBe(true);
  return [having.map(([name]) => name), configs.map(([name]) => name)];
}

describe("vitest adapter: the mark of longer extensions in an environment", SLOW, () => {
  it.each([
    ["none given", "test: { include }"],
    [
      "usual ones",
      'resolve: { extensions: [".mjs", ".js", ".ts", ".tsx", ".json", ".vue"] }, test: { include }',
    ],
    ["an empty list", "resolve: { extensions: [] }, test: { include }"],
    ["an empty one", 'resolve: { extensions: ["", ".ts"] }, test: { include }'],
    ["projects of their own", `test: { projects: [${inline("a")}, ${inline("b")}] }`],
  ])("is not there: %s", async (_, config) => {
    expect((await marked(config))[0]).toEqual([]);
  });

  it.each([
    ["the root's", `${WEB}, test: { include }`],
    [
      "one that does not begin with a dot",
      'resolve: { extensions: ["-web.ts", ".ts"] }, test: { include }',
    ],
    ["the tests' environment's", `environments: { ssr: { ${WEB} } }, test: { include }`],
    ["another environment's", `environments: { client: { ${WEB} } }, test: { include }`],
  ])("is there: %s", async (_, config) => {
    expect(await marked(config)).toEqual([[""], [""]]);
  });

  it("is on the project that has them, or takes them from the root, alone", async () => {
    const own = `test: { projects: [${inline("a", `${WEB}, `)}, ${inline("b")}] }`;
    expect(await marked(own)).toEqual([["a"], ["a", "b"]]);
    const root = `${WEB}, test: { projects: [${inline("a", "extends: true, ")}, ${inline("b", "extends: false, ")}] }`;
    expect(await marked(root)).toEqual([["a"], ["a", "b"]]);
  });
});

/*
 * Row 032-718: alike for a project whose settings can lead an import to a
 * file of another name. The usual alias for a folder is none of them.
 */
describe("vitest adapter: the mark of settings that lead imports", SLOW, () => {
  const alias = (entries: string) => `resolve: { alias: ${entries} }, test: { include }`;
  const plugin = (hooks: string) => `plugins: [{ name: "own", ${hooks} }], test: { include }`;
  const led = async (config: string) => (await marked(config, "leadsImports"))[0];

  it.each([
    ["none given", "test: { include }"],
    ["an alias for a folder", alias('{ "@": "/x/src", "~lib": "/x/lib" }')],
    ["a pattern for a folder", alias('[{ find: /^~\\/(.*)/, replacement: "/x/src/$1" }]')],
    ["an alias for a package", alias('{ react: "preact/compat" }')],
    ["one for a file of a package", alias('{ vue: "/x/node_modules/vue/dist/full.js" }')],
    ["one for the file of its name", alias('{ "lib/util": "/x/src/util.ts" }')],
    ["a plugin that resolves nothing", plugin("transform() {}")],
    ["longer extensions alone", `${WEB}, test: { include }`],
  ])("is not there: %s", async (_, config) => {
    expect(await led(config)).toEqual([]);
  });

  it.each([
    ["tsconfig paths", `${LED}, test: { include }`],
    ["those of the tests' environment", `environments: { ssr: { ${LED} } }, test: { include }`],
    ["a plugin that resolves", plugin("resolveId() {}")],
    ["one with an order", plugin('resolveId: { order: "pre", handler() {} }')],
    ["an alias for one file", alias('{ config: "/x/src/mine.js" }')],
    ["a pattern for one file", alias('[{ find: /[.]css$/, replacement: "/x/test/style.js" }]')],
    ["a pattern of names", alias('[{ find: /^cfg-(.*)$/, replacement: "/x/$1.local.js" }]')],
  ])("is there: %s", async (_, config) => {
    expect(await led(config)).toEqual([""]);
  });

  it("is on the project that has them alone", async () => {
    const own = `test: { projects: [${inline("a", `${LED}, `)}, ${inline("b")}] }`;
    expect(await led(own)).toEqual(["a"]);
  });
});

/*
 * Row 032-788: alike for a project whose workers evaluate a setup file again for
 * their next test file, and only there: until that row its hooks were missing.
 */
describe("vitest adapter: the mark of a setup file that is evaluated again", SLOW, () => {
  const SETUP = 'setupFiles: ["./test/setup.ts"]';
  const test = (options: string) => `test: { include, ${options} }`;
  const repeats = async (config: string) => (await marked(config, "repeatsSetup"))[0];

  it.each([
    ["with isolation", test(SETUP)],
    ["without a setup file", test("isolate: false")],
    ["in a vm pool", test(`isolate: false, pool: "vmThreads", ${SETUP}`)],
    ["the setup file of a package", test('isolate: false, setupFiles: ["vite"]')],
  ])("is not there: %s", async (_, config) => {
    expect(await repeats(config)).toEqual([]);
  });

  it.each([
    ["in processes", test(`isolate: false, ${SETUP}`)],
    ["in threads", test(`isolate: false, pool: "threads", ${SETUP}`)],
    ["beside one of a package", test('isolate: false, setupFiles: ["vite", "./test/setup.ts"]')],
  ])("is there: %s", async (_, config) => {
    expect(await repeats(config)).toEqual([""]);
  });

  it("is on the project that has them alone", async () => {
    const own = [`isolate: false, ${SETUP}`, SETUP].map(
      (options, n) => `{ test: { name: "p${n}", include, ${options} } }`,
    );
    expect(await repeats(`test: { projects: [${own}] }`)).toEqual(["p0"]);
  });
});
