import { describe, expect, it } from "vitest";
import { openFixture, SLOW } from "./helpers.js";

/*
 * Row 032-700: the environment of a project has a mark when an extension
 * that Vite adds to an import has several parts, at whatever level it is
 * given. No other project's environment has the field, so its keys stay.
 */
const WEB = 'resolve: { extensions: [".web.ts", ".ts", ".js"] }';
const inline = (name: string, more = "") => `{ ${more}test: { name: "${name}", include } }`;

/** The projects whose environment has the mark, of all of them. */
async function marked(config: string): Promise<[marked: string[], all: string[]]> {
  const fx = await openFixture("basic", {
    "vitest.config.ts": `import { include } from "./vitest.shared.ts";\nexport default { ${config} };\n`,
  });
  const configs = (await fx.adapter.environment()).map(
    (e) => [e.project, JSON.parse(e.resolvedConfig)] as const,
  );
  const having = configs.filter(([, c]) => Object.hasOwn(c, "longerExtensions"));
  for (const [, c] of having) expect(c.longerExtensions).toBe(true);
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
