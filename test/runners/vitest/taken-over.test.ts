import { describe, expect, it } from "vitest";
import { openFixture, paths, readsTest, ref, SLOW } from "./helpers.js";

/*
 * Row 032-718: in a running instance, a new file takes an import over under a
 * name that the import does not have. The settings say it, not the name.
 */
const which = (value: string) => `export const which = "${value}";\n`;
const config = (more: string) =>
  `import { include } from "./vitest.shared.ts";\nexport default { ${more} test: { include } };\n`;
const TSCONFIG = config("resolve: { tsconfigPaths: true },");
const tsconfig = (compilerOptions: object) => JSON.stringify({ compilerOptions });
const targets = (paths: Record<string, string[]>) => tsconfig({ paths });

interface Case {
  readonly files: Record<string, string>;
  /** What the test file imports. */
  readonly from: string;
  /** What is there at the start, and what comes. */
  readonly old: string;
  readonly fresh: string;
}

const led = (options: string, from: string, old: string, fresh: string): Case => ({
  files: { "vitest.config.ts": TSCONFIG, "tsconfig.json": options },
  from,
  old,
  fresh,
});
const plugin = (hook: string) =>
  config(
    `plugins: [{ name: "own", enforce: "pre", async resolveId(id, from) { ${hook} } }],`,
  ).replace(/^/, 'import { existsSync } from "node:fs";\n');

const CASES: Record<string, Case> = {
  "the first of two folders": led(
    targets({ "@/*": ["./src/near/*", "./src/far/*"] }),
    "@/thing",
    "src/far/thing.ts",
    "src/near/thing.ts",
  ),
  "a target of another name": led(
    targets({ config: ["./config/local.ts", "./config/default.ts"] }),
    "config",
    "config/default.ts",
    "config/local.ts",
  ),
  "a target with the star in the middle": led(
    targets({ "@lib/*": ["./overrides/*.ts", "./src/*/main.ts"] }),
    "@lib/foo",
    "src/foo/main.ts",
    "overrides/foo.ts",
  ),
  "one of rootDirs": led(
    tsconfig({ rootDirs: ["./test", "./made"] }),
    "./thing",
    "made/thing.ts",
    "test/thing.ts",
  ),
  "a target in a folder that is new": led(
    tsconfig({ paths: { "#own": ["./made/deep/own.ts", "./src/usual.ts"] } }),
    "#own",
    "src/usual.ts",
    "made/deep/own.ts",
  ),
  "what a plugin looks for": {
    files: {
      "vitest.config.ts": plugin(
        'const at = import.meta.dirname; const own = at + "/own/picked.ts"; if (id === "picked") return existsSync(own) ? own : at + "/src/usual.ts";',
      ),
    },
    from: "picked",
    old: "src/usual.ts",
    fresh: "own/picked.ts",
  },
};

describe("vitest adapter: a new file that takes an import over", SLOW, () => {
  it.each(Object.entries(CASES))("%s", async (_, { files, from, old, fresh }) => {
    const file = "test/taken.test.ts";
    const fx = await openFixture("basic", {
      ...files,
      [old]: which("old"),
      [file]: readsTest(from, "old"),
    });
    const run = async () => {
      const report = await fx.adapter.run([ref(file)], fx.runOptions());
      return report.results.map((r) => r.outcome);
    };
    const walk = async () => (await fx.adapter.closure(ref(file))).paths;
    expect(await walk()).toContain(old);
    expect(await run()).toEqual(["pass"]);

    fx.write(fresh, which("new"));
    await fx.adapter.invalidate([{ path: fresh, kind: "add" }]);

    expect(paths(await fx.adapter.affected([fresh]))).toEqual([file]);
    expect(await walk()).toContain(fresh);
    expect(await run()).toEqual(["fail"]);

    fx.remove(fresh);
    await fx.adapter.invalidate([{ path: fresh, kind: "delete" }]);
    expect(await walk()).toContain(old);
    expect(await run()).toEqual(["pass"]);

    fx.write(fresh, which("new"));
    await fx.adapter.invalidate([{ path: fresh, kind: "add" }]);
    expect(await run()).toEqual(["fail"]);
  });

  it("a new package.json gives the folder of a target another entry", async () => {
    const file = "test/taken.test.ts";
    const fx = await openFixture("basic", {
      "vitest.config.ts": TSCONFIG,
      "tsconfig.json": targets({ box: ["./src/box"] }),
      "src/box/index.ts": which("old"),
      "src/box/other.ts": which("new"),
      [file]: readsTest("box", "old"),
    });
    const outcomes = async () =>
      (await fx.adapter.run([ref(file)], fx.runOptions())).results.map((r) => r.outcome);
    expect(await outcomes()).toEqual(["pass"]);

    const manifest = "src/box/package.json";
    fx.write(manifest, '{ "main": "./other.ts" }');
    await fx.adapter.invalidate([{ path: manifest, kind: "add" }]);
    expect(await outcomes()).toEqual(["fail"]);

    fx.write(manifest, '{ "main": "./index.ts" }');
    await fx.adapter.invalidate([{ path: manifest, kind: "change" }]);
    expect(await outcomes()).toEqual(["pass"]);

    fx.write(manifest, '{ "main": "./other.ts" }');
    await fx.adapter.invalidate([{ path: manifest, kind: "change" }]);
    expect(await outcomes()).toEqual(["fail"]);

    fx.remove(manifest);
    await fx.adapter.invalidate([{ path: manifest, kind: "delete" }]);
    expect(await outcomes()).toEqual(["pass"]);
  });

  it("a deleted file that nothing imports gives an import back", async () => {
    const file = "test/taken.test.ts";
    const fx = await openFixture("basic", {
      "vitest.config.ts": plugin(
        'const at = import.meta.dirname; if (id === "picked") return at + (existsSync(at + "/flag.txt") ? "/src/one.ts" : "/src/two.ts");',
      ),
      "flag.txt": "",
      "src/one.ts": which("old"),
      "src/two.ts": which("new"),
      [file]: readsTest("picked", "old"),
    });
    const outcomes = async () =>
      (await fx.adapter.run([ref(file)], fx.runOptions())).results.map((r) => r.outcome);
    expect(await outcomes()).toEqual(["pass"]);

    fx.remove("flag.txt");
    await fx.adapter.invalidate([{ path: "flag.txt", kind: "delete" }]);
    expect(await outcomes()).toEqual(["fail"]);
  });

  it.each([
    [
      "an alias",
      'resolve: { alias: { optional: import.meta.dirname + "/src/mine.js" } },',
      "optional",
    ],
    ["a mapping", "resolve: { tsconfigPaths: true },", "@/mine.js"],
    [
      "an alias for its folder",
      'resolve: { alias: { "@": import.meta.dirname + "/src" } },',
      "@/mine.js",
    ],
    ["the root", "", "/src/mine.js"],
  ])("a file that was not there, behind %s", async (_, settings, from) => {
    const file = "test/taken.test.ts";
    const fx = await openFixture("basic", {
      "vitest.config.ts": config(settings),
      "tsconfig.json": targets({ "@/*": ["./src/*"] }),
      [file]: `import { expect, it } from "vitest";
const which = await import("${from}").then((m) => m.which, () => "old");
it("a", () => expect(which).toBe("old"));
`,
    });
    const outcomes = async () =>
      (await fx.adapter.run([ref(file)], fx.runOptions())).results.map((r) => r.outcome);
    expect(await outcomes()).toEqual(["pass"]);

    fx.write("src/mine.js", which("new"));
    await fx.adapter.invalidate([{ path: "src/mine.js", kind: "add" }]);
    expect(await outcomes()).toEqual(["fail"]);

    fx.remove("src/mine.js");
    await fx.adapter.invalidate([{ path: "src/mine.js", kind: "delete" }]);
    expect(await outcomes()).toEqual(["pass"]);
  });

  it("a missing file behind an alias ends its test's failure when it comes", async () => {
    const file = "test/taken.test.ts";
    const fx = await openFixture("basic", {
      "vitest.config.ts": config('resolve: { alias: { "@": import.meta.dirname + "/src" } },'),
      [file]: readsTest("@/mine.js", "new"),
    });
    const outcomes = async () =>
      (await fx.adapter.run([ref(file)], fx.runOptions())).results.map((r) => r.outcome);
    expect(await outcomes()).not.toEqual(["pass"]);

    fx.write("src/mine.js", which("new"));
    await fx.adapter.invalidate([{ path: "src/mine.js", kind: "add" }]);
    expect(await outcomes()).toEqual(["pass"]);
  });
});
