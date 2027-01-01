import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { TestProject } from "vitest/node";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { InvalidatedPath, RunnerClosure } from "../../../src/core/types/runner.js";
import { importClosure } from "../../../src/runners/vitest/graph.js";
import { TurnImports } from "../../../src/runners/vitest/turn-imports.js";
import { type FixtureProject, openFixture, outcomes, ref, SLOW } from "./helpers.js";

/*
 * Row 032-1379: the walks of one turn work out the imports of a module once.
 * Each must answer as it would alone, and nothing may outlive the turn or the
 * transform that it was read from.
 */

const dirs: string[] = [];
// Runs before the fixture's own `afterEach`: a held walk is let go, so a failed test still closes.
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const value = (...lines: string[]) => [...lines, "export const value = 1;", ""].join("\n");
const testOf = (...lines: string[]) =>
  [
    ...lines,
    'import { expect, it } from "vitest";',
    'it("holds", () => expect(1).toBe(1));',
    "",
  ].join("\n");

// In two parts, or Vitest takes it for a setting of this file.
const DOCBLOCK = ["// @vitest", "environment jsdom"].join("-");

const FILES: Record<string, string> = {
  // Two projects, whose alias of one name leads to two folders.
  "vitest.config.ts": [
    'import { fileURLToPath } from "node:url";',
    "const at = (path: string) => fileURLToPath(new URL(path, import.meta.url));",
    "const project = (name: string) => ({",
    // biome-ignore lint/suspicious/noTemplateCurlyInString: the fixture's own template
    "  resolve: { alias: { side: at(`./src/${name}`) } },",
    // biome-ignore lint/suspicious/noTemplateCurlyInString: the fixture's own template
    '  test: { name, root: at("."), include: [`test/${name}/*.test.ts`, "test/both/*.test.ts"] },',
    "});",
    'export default { test: { projects: [project("left"), project("right")] } };',
    "",
  ].join("\n"),
  "src/hub.ts": value('import "./ring-a.ts";', 'import "side/own.ts";', 'import "./later";'),
  "src/ring-a.ts": value('import "./ring-b.ts";'),
  "src/ring-b.ts": value('import "./ring-c.ts";', 'import "./ring-a.ts";'),
  "src/ring-c.ts": value('import "./ring-b.ts";', 'import "./hub.ts";'),
  "src/left/own.ts": value('import "../only-left.ts";'),
  "src/right/own.ts": value('import "../only-right.ts";'),
  "src/only-left.ts": value(),
  "src/only-right.ts": value('import "no-such-package/part";'),
  "src/globs.ts": value('export const parts = import.meta.glob("./parts/*.ts");'),
  "src/parts/one.ts": value('import "../ring-b.ts";'),
  "src/parts/two.ts": value(),
  "src/computed.ts": value(
    // biome-ignore lint/suspicious/noTemplateCurlyInString: the fixture's own template
    "export const part = (name: string) => import(`./parts/${name}.ts`);",
    'export const late = () => import("./only-late.ts");',
  ),
  "src/only-late.ts": value('import { createRequire } from "node:module";'),
  // Vite sees no import in a `require`: only the disk says where it leads.
  "src/needs.ts": value(
    'import { createRequire } from "node:module";',
    "const require = createRequire(import.meta.url);",
    'export const needed = () => require("./made.cjs");',
  ),
  "src/deep.cjs": "module.exports = 1;\n",
  "src/other.ts": value('import "./only-other.ts";'),
  "src/only-other.ts": value(),
  "test/both/hub.test.ts": testOf('import "../../src/hub.ts";'),
  "test/both/needs.test.ts": testOf('import "../../src/needs.ts";'),
  "test/both/ring.test.ts": testOf('import "../../src/ring-c.ts";'),
  "test/both/globs.test.ts": testOf('import "../../src/globs.ts";', 'import "side/own.ts";'),
  "test/both/computed.test.ts": testOf('import "../../src/computed.ts";'),
  "test/left/dom.test.ts": `${DOCBLOCK}\n${testOf('import "../../src/hub.ts";')}`,
  "test/right/node.test.ts": testOf('import "../../src/hub.ts";', 'import "../../src/other.ts";'),
};

/** Each walk in a turn of its own: nothing is shared. */
async function alone(fx: FixtureProject, tests: readonly TestFileRef[]) {
  const walks: RunnerClosure[] = [];
  for (const test of tests) walks.push(await fx.adapter.closure(test));
  return walks;
}
const together = (fx: FixtureProject, tests: readonly TestFileRef[]) =>
  Promise.all(tests.map((test) => fx.adapter.closure(test)));

/** Without the order of a walk's lists, which follows the transforms that Vite still had to make. */
const unordered = (walks: readonly RunnerClosure[]) =>
  walks.map(({ imports, packages, ...rest }) => ({
    ...rest,
    builtins: packages?.builtins,
    packages: packages?.imports.map((entry) => JSON.stringify(entry)).sort(),
    imports: imports?.map((entry) => JSON.stringify(entry)).sort(),
  }));

const named = (walks: readonly RunnerClosure[], path: string) =>
  walks
    .filter((walk) => walk.paths.includes(path))
    .map(({ testFile }) => `${testFile.project} ${testFile.path.slice("test/".length)}`);

/**
 * Two walks in one turn that both come to `src/hub.ts`. The first has ended, and the
 * second waits for the transform of a module before it, until `later` is called.
 */
async function heldTurn(files: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), "squeal-032-1379-"));
  dirs.push(dir);
  const [hold, under] = [join(dir, "hold"), join(dir, "under")];
  writeFileSync(hold, "");
  const fx = await openFixture("basic", {
    "vitest.config.ts": [
      'import { existsSync, writeFileSync } from "node:fs";',
      'import { setTimeout as delay } from "node:timers/promises";',
      `const [hold, under] = ${JSON.stringify([hold, under])};`,
      "export default {",
      '  test: { include: ["test/**/*.test.ts"] },',
      '  plugins: [{ name: "holds", async transform(_: string, id: string) {',
      '    if (!id.endsWith("/src/held.ts") || !existsSync(hold)) return;',
      "    writeFileSync(under, '');",
      "    while (existsSync(hold)) await delay(5);",
      "  } }],",
      "};",
      "",
    ].join("\n"),
    "src/held.ts": value('import "./hub.ts";'),
    "test/first.test.ts": testOf('import "../src/hub.ts";'),
    "test/second.test.ts": testOf('import "../src/held.ts";'),
    ...files,
  });
  const second = ref("test/second.test.ts");
  const [first, walk] = [ref("test/first.test.ts"), second].map((test) => fx.adapter.closure(test));
  if (first === undefined || walk === undefined) throw new Error("no walks");
  await expect.poll(() => existsSync(under), { timeout: 20_000 }).toBe(true);
  // The answers of a turn come together, so only time says that the first has ended.
  await new Promise((resolve) => setTimeout(resolve, 200));
  const later = () => {
    rmSync(hold);
    return walk;
  };
  return { fx, first, second, later };
}

describe("vitest adapter: the walks of a turn share what they find (032-1379)", SLOW, () => {
  it("answers as each walk alone, before and after every kind of edit", async () => {
    const fx = await openFixture("basic", FILES);
    const tests = await fx.adapter.testFiles();
    expect(tests).toHaveLength(12);
    const same = async () => {
      const shared = await together(fx, tests);
      expect(unordered(shared)).toEqual(unordered(await alone(fx, tests)));
      return shared;
    };
    const edit = async (path: string, text: string | null, kind: InvalidatedPath["kind"]) => {
      if (text === null) fx.remove(path);
      else fx.write(path, text);
      await fx.adapter.invalidate([{ path, kind }]);
      return same();
    };
    const hub = ["both/computed", "both/globs", "both/hub", "both/ring"];
    const both = (names: string[]) =>
      ["left", "right"].flatMap((p) => names.map((name) => `${p} ${name}.test.ts`));

    let walks = await same();
    expect(named(walks, "src/only-left.ts").every((name) => name.startsWith("left "))).toBe(true);
    expect(named(walks, "src/only-right.ts").every((name) => name.startsWith("right "))).toBe(true);
    expect(named(walks, "src/only-other.ts")).toEqual(["right right/node.test.ts"]);
    // By the glob and by the computed name, which both lead back into the ring.
    expect(named(walks, "src/hub.ts")).toEqual(
      expect.arrayContaining(both(hub.filter((name) => name !== "both/computed"))),
    );
    expect(walks.some((walk) => (walk.globs ?? []).length > 0)).toBe(true);
    expect(walks.flatMap((walk) => walk.packages?.imports ?? [])).toContainEqual(
      expect.objectContaining({ name: "jsdom" }),
    );

    // New bytes alone.
    walks = await edit("src/ring-b.ts", `${FILES["src/ring-b.ts"]}// more\n`, "change");
    const moved = named(walks, "src/only-other.ts");
    // Another import.
    walks = await edit("src/ring-b.ts", value('import "./other.ts";'), "change");
    expect(named(walks, "src/only-other.ts").length).toBeGreaterThan(moved.length);
    // A file that an import has waited for, with an import of its own.
    expect(named(walks, "src/only-late.ts")).toHaveLength(2);
    walks = await edit("src/later.ts", value('import "./only-late.ts";'), "add");
    expect(named(walks, "src/only-late.ts").length).toBeGreaterThan(2);
    walks = await edit("src/later.ts", null, "delete");
    expect(named(walks, "src/only-late.ts")).toHaveLength(2);
    // The same for a `require`, whose importer Vite does not read again.
    expect(named(walks, "src/deep.cjs")).toEqual([]);
    walks = await edit("src/made.cjs", 'module.exports = require("./deep.cjs");\n', "add");
    expect(named(walks, "src/deep.cjs")).toEqual(both(["both/needs"]));
    walks = await edit("src/made.cjs", null, "delete");
    expect(named(walks, "src/deep.cjs")).toEqual([]);
    // A file that Vite cannot read, and its repair.
    walks = await edit("src/other.ts", "import {", "change");
    expect(named(walks, "src/only-other.ts")).toEqual([]);
    walks = await edit("src/other.ts", FILES["src/other.ts"] as string, "change");
    expect(named(walks, "src/only-other.ts").length).toBeGreaterThan(moved.length);
  });

  it("takes the imports of the bytes that it names, when a run drops a transform meanwhile", async () => {
    const { fx, first, second, later } = await heldTurn({
      "src/hub.ts": value('import "./before.ts";'),
      "src/before.ts": value(),
      "src/after.ts": value(),
      "test/beside.test.ts": testOf(),
    });
    // The first walk has read the hub. Now it has other bytes, which a run finds.
    fx.write("src/hub.ts", value('import "./after.ts";'));
    expect(outcomes(await fx.adapter.run([ref("test/beside.test.ts")], fx.runOptions()))).toEqual([
      "pass",
    ]);
    const walk = await later();
    expect((await first).paths).toContain("src/before.ts");
    const told = walk.imports?.find((file) => file.path === "src/hub.ts");
    expect(told?.static).toEqual(["src/after.ts"]);
    expect(walk.paths).toContain("src/after.ts");
    expect(walk).toEqual(await fx.adapter.closure(second));
  });

  /*
   * A file can come, go or stand before another while the walks go on. Git can
   * ignore it, so nothing else tells the engine what a key lacks. The first walk
   * has asked the disk. The other one must not take its answer.
   */
  const deep = 'module.exports = require("./deep.cjs");\n';
  const needs = (name: string) =>
    value(
      'import { createRequire } from "node:module";',
      "const require = createRequire(import.meta.url);",
      `export const needed = () => require("${name}");`,
    );
  it.each([
    { what: "a required file comes", hub: needs("./made.cjs"), now: { "src/made.cjs": deep } },
    {
      what: "a required folder comes",
      hub: needs("./made"),
      now: { "src/made/index.js": deep.replace("./", "../") },
    },
    {
      what: "a file stands before the one that was found",
      hub: needs("./made"),
      had: { "src/made.json": "{}" },
      now: { "src/made.js": deep },
    },
    {
      what: "a file stands before the folder that was found",
      hub: needs("./made"),
      had: { "src/made/index.js": "" },
      now: { "src/made.js": deep },
    },
    {
      what: "the file before the one that is found goes",
      hub: needs("./made"),
      had: { "src/made.js": "", "src/made.json": "{}" },
      now: { "src/made.js": null },
      names: ["src/made.json"],
    },
    {
      what: "an imported file comes",
      hub: value('import "./made.js";'),
      now: { "src/made.js": 'import "./deep.cjs";\n' },
    },
    {
      what: "an imported file goes",
      hub: value('import "./made.js";'),
      had: { "src/made.js": "" },
      now: { "src/made.js": null },
      names: ["public/src/made.js", "src/made.js.ts"],
    },
  ])("asks the disk itself when $what meanwhile", async ({ hub, had = {}, now, names }) => {
    const files = { "src/hub.ts": hub, "src/deep.cjs": "module.exports = 1;\n", ...had };
    const { fx, first, second, later } = await heldTurn(files);
    for (const [path, text] of Object.entries(now)) {
      if (text === null) fx.remove(path);
      else fx.write(path, text);
    }
    const walk = await later();
    const [early, alone] = [await first, await fx.adapter.closure(second)];
    for (const name of names ?? ["src/deep.cjs"]) {
      expect(early.paths, "the first walk ended before").not.toContain(name);
      expect(walk.paths).toContain(name);
    }
    expect(walk).toEqual(alone);
  });

  /*
   * One walk asks for a path once, and two of its modules import it. A file that comes
   * between is named as missing. One that goes has the walk made again.
   */
  it.each([
    { what: "comes", had: {}, now: 'import "./deep.cjs";\n', kind: "add" as const },
    { what: "goes", had: { "src/made.js": "" }, now: null, kind: "delete" as const },
  ])("names an imported file that $what between two questions of one walk", async (scene) => {
    const { fx, second, later } = await heldTurn({
      "src/hub.ts": value('import "./made.js";'),
      "src/deep.cjs": "module.exports = 1;\n",
      // The walk comes to the hub at once, and to `held.ts` when it is let go.
      "test/second.test.ts": testOf('import "../src/hub.ts";', 'import "../src/held.ts";'),
      "src/held.ts": value('import "./made.js";'),
      ...scene.had,
    });
    if (scene.now === null) fx.remove("src/made.js");
    else fx.write("src/made.js", scene.now);
    const { paths } = await later();
    expect(paths).toContain("src/made.js");
    expect(paths).not.toContain("src/deep.cjs");

    await fx.adapter.invalidate([{ path: "src/made.js", kind: scene.kind }]);
    const after = await fx.adapter.closure(second);
    expect(after.paths.includes("src/deep.cjs")).toBe(scene.kind === "add");
    // A name that is looked for only while the file is not there.
    expect(after.paths.includes("src/made.js.ts")).toBe(scene.kind === "delete");
  });

  /*
   * The hub asks for `a.txt` and finds it. It goes, and then `held.ts` reads the file of
   * that name in the public folder. Nothing but this walk can name that one.
   */
  it("names the public file that is read when the found one has gone meanwhile", async () => {
    const { fx, later } = await heldTurn({
      "a.txt": "old",
      "public/a.txt": "old",
      "src/hub.ts": value(
        'import { createRequire } from "node:module";',
        "const require = createRequire(import.meta.url);",
        'export const found = () => require.resolve("../a.txt");',
      ),
      "test/second.test.ts": testOf('import "../src/hub.ts";', 'import "../src/held.ts";'),
      "src/held.ts": 'export { default } from "/a.txt?raw";\n',
    });
    fx.remove("a.txt");
    expect((await later()).paths).toContain("public/a.txt");
  });

  it("reads a module once for all walks of a turn, and again when Vite serves another", async () => {
    const root = mkdtempSync(join(tmpdir(), "squeal-032-1379-"));
    dirs.push(root);
    const at = (name: string) => join(root, name);
    for (const name of ["a.ts", "b.ts", "hub.ts", "leaf.ts"]) writeFileSync(at(name), "");
    let reads = 0;
    const transform = (...names: string[]) => ({
      code: "",
      get deps() {
        reads += 1;
        return names.map((name) => `/${name}`);
      },
    });
    const served = new Map<string, { transformResult: object; url: string }>();
    const serve = (name: string, ...deps: string[]) =>
      served.set(at(name), { transformResult: transform(...deps), url: `/${name}` });
    serve("a.ts", "hub.ts");
    serve("b.ts", "hub.ts");
    serve("hub.ts", "leaf.ts");
    serve("leaf.ts");
    const project = {
      name: "",
      config: { root },
      vite: {
        config: { root, publicDir: "", resolve: { alias: [] } },
        environments: { ssr: { moduleGraph: { getModuleById: (id: string) => served.get(id) } } },
      },
    } as unknown as TestProject;
    const walk = async (name: string, turn?: TurnImports) => {
      reads = 0;
      const { files } = await importClosure(project, [at(name)], turn?.of);
      return { files: [...files].map((file) => file.slice(root.length + 1)), reads };
    };

    const each = (await walk("leaf.ts")).reads;
    const turn = new TurnImports();
    expect(await walk("a.ts", turn)).toEqual({
      files: ["a.ts", "hub.ts", "leaf.ts"],
      reads: 3 * each,
    });
    expect(await walk("b.ts", turn)).toEqual({ files: ["b.ts", "hub.ts", "leaf.ts"], reads: each });
    serve("hub.ts");
    expect(await walk("b.ts", turn)).toEqual({ files: ["b.ts", "hub.ts"], reads: each });
    expect((await walk("b.ts")).reads).toBe(2 * each);
  });
});
