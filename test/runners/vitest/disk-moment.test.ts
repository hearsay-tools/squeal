import fs, { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { TestProject } from "vitest/node";
import type { InvalidatedPath } from "../../../src/core/types/runner.js";
import { askedAtOnce, hearHooks, meetsTransform } from "../../../src/runners/vitest/disk-moment.js";
import { importClosure } from "../../../src/runners/vitest/graph.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { type FixtureProject, openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-1410: a walk remembers whether a file is there, but only until it waits for
 * anything. A walk must never give what the disk could not have told it.
 */

const dirs: string[] = [];
const scratch = () => {
  const dir = mkdtempSync(join(tmpdir(), "squeal-032-1410-"));
  dirs.push(dir);
  return dir;
};
// Runs before the fixture's own `afterEach`: a held walk is let go, so a failed test still closes.
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("one moment of the disk (032-1410)", () => {
  const nextRead = () => new Promise((resolve) => setImmediate(resolve));

  it("keeps an answer, yes or no, while only our own work goes on", async () => {
    const file = join(scratch(), "a");
    const there = askedAtOnce();
    expect(there(file)).toBe(false);
    writeFileSync(file, "");
    await Promise.resolve();
    expect(there(file)).toBe(false);
    await nextRead();
    expect(there(file)).toBe(true);
    rmSync(file);
    await Promise.resolve();
    expect(there(file)).toBe(true);
    await nextRead();
    expect(there(file)).toBe(false);
  });

  it("forgets it before the next callback of the same turn of the event loop", async () => {
    const file = join(scratch(), "a");
    const there = askedAtOnce();
    const told: boolean[] = [];
    await Promise.all(
      [1, 2].map(
        () =>
          new Promise<void>((resolve) =>
            setImmediate(() => {
              told.push(there(file));
              writeFileSync(file, "");
              resolve();
            }),
          ),
      ),
    );
    expect(told).toEqual([false, true]);
  });

  it("follows a file that becomes a folder", async () => {
    const at = join(scratch(), "a");
    const there = askedAtOnce();
    writeFileSync(at, "");
    expect([there(at), there(join(at, "b"))]).toEqual([true, false]);
    rmSync(at);
    mkdirSync(at);
    writeFileSync(join(at, "b"), "");
    await nextRead();
    expect([there(at), there(join(at, "b"))]).toEqual([true, true]);
  });

  it("forgets it at each transform that no walk has met", () => {
    const file = join(scratch(), "a");
    const [there, beside] = [askedAtOnce(), askedAtOnce()];
    const transform = {};
    meetsTransform(transform);
    expect([there(file), beside(file)]).toEqual([false, false]);
    writeFileSync(file, "");
    meetsTransform(transform);
    expect([there(file), beside(file)]).toEqual([false, false]);
    meetsTransform({});
    expect([there(file), beside(file)]).toEqual([true, true]);
  });

  /** A plugin container whose hooks end when the test says so. */
  function hooks() {
    const ends: Record<string, () => void> = {};
    const hook = (id: string) =>
      new Promise((resolve) => {
        ends[id] = () => resolve(null);
      });
    const container = { resolveId: hook, load: hook, transform: hook, watchChange: hook };
    hearHooks(container as never);
    return { container, ends };
  }

  it("keeps none while a plugin's hook that began or ended just now can still move files", async () => {
    const file = join(scratch(), "a");
    const { container, ends } = hooks();
    const there = askedAtOnce();
    expect(there(file)).toBe(false);
    void container.load("a");
    expect(there(file)).toBe(false);
    await Promise.resolve();
    writeFileSync(file, "");
    expect(there(file)).toBe(true);
    // Another one ends, which the first can have waited for.
    void container.transform("b");
    await nextRead();
    expect(there(file)).toBe(true);
    ends.b?.();
    await Promise.resolve();
    expect(there(file)).toBe(true);
    rmSync(file);
    expect(there(file)).toBe(false);
    ends.a?.();
    await nextRead();
  });

  it("keeps it again when no hook goes on, and while one waits since an earlier moment", async () => {
    const file = join(scratch(), "a");
    const { container, ends } = hooks();
    const there = askedAtOnce();
    void container.resolveId("a");
    void container.load("b");
    await nextRead();
    expect(there(file)).toBe(false);
    writeFileSync(file, "");
    expect(there(file)).toBe(false);
    ends.a?.();
    ends.b?.();
    await Promise.resolve();
    expect(there(file)).toBe(true);
    rmSync(file);
    expect(there(file)).toBe(true);
  });

  it("asks once for a file that many modules import", async () => {
    const root = scratch();
    const at = (name: string) => join(root, name);
    const names = Array.from({ length: 12 }, (_, i) => `m${i}.ts`);
    for (const name of names) writeFileSync(at(name), "");
    const transform = { code: "", deps: names.map((name) => `/${name}`) };
    const served = new Map(
      names.map((name) => [at(name), { transformResult: { ...transform }, url: `/${name}` }]),
    );
    const project = {
      name: "",
      config: { root },
      vite: {
        config: { root, publicDir: at("public"), resolve: { alias: [] } },
        environments: { ssr: { moduleGraph: { getModuleById: (id: string) => served.get(id) } } },
      },
    } as unknown as TestProject;
    const asked = vi.spyOn(fs, "existsSync");
    syncBuiltinESMExports();
    try {
      // The first walk meets twelve new transforms.
      await importClosure(project, [at("m0.ts")]);
      asked.mockClear();
      const { files } = await importClosure(project, [at("m0.ts")]);
      expect(files.size).toBe(12);
      // Each of the twelve imports all twelve.
      expect(asked.mock.calls.filter(([path]) => String(path).startsWith(root))).toHaveLength(12);
    } finally {
      asked.mockRestore();
      syncBuiltinESMExports();
    }
  });
});

const TEST = ref("x.test.ts");
type Held = "held" | "tail";

/**
 * One walk that waits for the transform of `src/held.ts` and then of `src/tail.ts`, which
 * `held` imports. `src/early.ts` has been read before. What `meanwhile` has for a module
 * is done while its transform waits. Returns the paths of this walk, and of the next one
 * after the engine told of `changes`, which must be those of a new host.
 */
async function walkWhile(
  files: Record<string, string>,
  meanwhile: Partial<Record<Held, (fx: FixtureProject) => void>>,
  ...changes: InvalidatedPath[]
) {
  const dir = scratch();
  const names = Object.keys(meanwhile) as Held[];
  for (const name of names) writeFileSync(join(dir, name), "");
  const fx = await openFixture("basic", {
    "vitest.config.ts": [
      'import { existsSync, writeFileSync } from "node:fs";',
      'import { setTimeout as delay } from "node:timers/promises";',
      "export default {",
      '  test: { include: ["*.test.ts"] },',
      '  plugins: [{ name: "holds", enforce: "pre", async transform(_: string, id: string) {',
      `    const hold = ${JSON.stringify(dir)} + id.slice(id.lastIndexOf("/")).replace(".ts", "");`,
      '    if (!id.includes("/src/") || !existsSync(hold)) return;',
      '    writeFileSync(hold + ".under", "");',
      "    while (existsSync(hold)) await delay(5);",
      "  } }],",
      "};",
      "",
    ].join("\n"),
    [TEST.path]: 'import "./src/early.ts"; import "./src/held.ts";',
    "src/tail.ts": "export const tail = 1;\n",
    "src/deep.ts": "export const deep = 1;\n",
    ...files,
  });
  const walk = fx.adapter.closure(TEST);
  for (const name of names) {
    await expect.poll(() => existsSync(join(dir, `${name}.under`)), { timeout: 20_000 }).toBe(true);
    // Time for the modules beside it: nothing else says that the walk has read them.
    await new Promise((resolve) => setTimeout(resolve, 200));
    meanwhile[name]?.(fx);
    rmSync(join(dir, name));
  }
  const first = (await walk).paths;
  await fx.adapter.invalidate(changes);
  const next = (await fx.adapter.closure(TEST)).paths;
  const fresh = await createVitestAdapter({ root: fx.root });
  try {
    expect([...next].sort()).toEqual([...(await fresh.closure(TEST)).paths].sort());
  } finally {
    await fresh.close();
  }
  return { first, next };
}

describe("vitest adapter: the disk moves during one walk (032-1410)", SLOW, () => {
  const made = { "src/early.ts": 'import "./made.js";', "src/held.ts": 'import "./made.js";' };
  const deep = 'import "./deep.ts";';

  it("a file comes", async () => {
    const comes = { held: (fx: FixtureProject) => fx.write("src/made.js", deep) };
    const { first, next } = await walkWhile(made, comes, { path: "src/made.js", kind: "add" });
    expect(first).toContain("src/made.js");
    expect(next).toContain("src/deep.ts");
  });

  it("a file goes", async () => {
    const goes = { held: (fx: FixtureProject) => fx.remove("src/made.js") };
    const files = { ...made, "src/made.js": deep };
    const { first, next } = await walkWhile(files, goes, { path: "src/made.js", kind: "delete" });
    expect(first).toContain("src/made.js");
    expect(next).not.toContain("src/deep.ts");
  });

  it("a file becomes a folder", async () => {
    const turns = {
      held: (fx: FixtureProject) => {
        fx.remove("src/made.js");
        fx.write("src/made.js/index.js", deep);
      },
    };
    const files = { ...made, "src/made.js": deep };
    const { first } = await walkWhile(
      files,
      turns,
      { path: "src/made.js", kind: "delete" },
      { path: "src/made.js/index.js", kind: "add" },
    );
    expect(first).toContain("src/made.js");
  });

  /*
   * `early` finds `a.txt`. It goes, and `held` reads the file of that name in the public
   * folder. Only this walk can name that one, also when `a.txt` is back at its end: a
   * walk that kept its first answer gave a wrong pass (`reviews/row-1379b.md`, B1).
   */
  const shadowed = {
    "a.txt": "root",
    "public/a.txt": "public",
    "src/early.ts": [
      'import { createRequire } from "node:module";',
      "const require = createRequire(import.meta.url);",
      'export const found = () => require.resolve("../a.txt");',
    ].join("\n"),
    "src/held.ts": 'export { default } from "/a.txt?raw"; import "./tail.ts";',
  };
  const goes = (fx: FixtureProject) => fx.remove("a.txt");

  it("a file goes that hid one in the public folder", async () => {
    const { first } = await walkWhile(shadowed, { held: goes }, { path: "a.txt", kind: "delete" });
    expect(first).toContain("public/a.txt");
  });

  it("the same, and it is back before the walk ends", async () => {
    const back = (fx: FixtureProject) => fx.write("a.txt", "root");
    const { first } = await walkWhile(
      shadowed,
      { held: goes, tail: back },
      { path: "a.txt", kind: "change" },
    );
    expect(first).toContain("public/a.txt");
  });
});

describe("vitest adapter: a plugin moves a file while a walk goes on (032-1410)", SLOW, () => {
  /*
   * Review row-1410: the walk of `x.test.ts` waits for nothing, all its modules are read.
   * Beside it a walk begins whose test file is new, so a plugin's `resolveId` runs between
   * two steps of the first one. `early` finds `a.txt`, the plugin moves it away, and
   * `late`, eighty imports further, names the file in the public folder.
   */
  const chain = Array.from({ length: 80 }, (_, i) => [
    `src/c${i}.ts`,
    i === 79 ? 'import "./late.ts";' : `import "./c${i + 1}.ts";`,
  ]);
  const files = (hook: string) => ({
    "vitest.config.ts": [
      'import { existsSync, renameSync } from "node:fs";',
      "const at = (name: string) => `${import.meta.dirname}/${name}`;",
      "const move = () => existsSync(at('now')) && existsSync(at('a.txt')) && renameSync(at('a.txt'), at('gone.txt'));",
      "export default {",
      '  test: { include: ["*.test.ts"] },',
      `  plugins: [{ name: "moves", enforce: "pre", resolveId: { order: "pre", ${hook} } }],`,
      "};",
      "",
    ].join("\n"),
    "a.txt": "root",
    "public/a.txt": "public",
    [TEST.path]: 'import "./src/early.ts"; import "./src/c0.ts";',
    "y.test.ts": "export {};",
    "src/early.ts": 'export { default } from "/a.txt?raw";',
    "src/late.ts": 'export { default } from "/a.txt?raw";',
    ...Object.fromEntries(chain),
  });

  it.each([9, 60, 150])("%i steps of its own later", async (steps) => {
    const hook = `async handler(id: string) { if (!id.endsWith("y.test.ts")) return; for (let i = 0; i < ${steps}; i++) await null; move(); }`;
    const fx = await openFixture("basic", files(hook));
    await fx.adapter.closure(TEST);
    fx.write("now", "");
    const [walk] = await Promise.all([
      fx.adapter.closure(TEST),
      fx.adapter.closure(ref("y.test.ts")),
    ]);
    expect(existsSync(join(fx.root, "a.txt"))).toBe(false);
    expect(walk.paths).toContain("public/a.txt");
  });
});
