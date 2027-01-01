import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-609: a test that expects an import to fail read the absence of a
 * file. Nothing says so when the test computes the specifier: Vite resolves it
 * in the runner's process, where no recorder looks.
 */

const INSTALLS = ["vitest", "vitest-4.1"];

/** What a computed import of `specifier` (code) finds. */
const fails = (specifier: string) =>
  `import(/* @vite-ignore */ ${specifier}).then(() => "found", () => "missing")`;
const expecting = (value: string, head = "") =>
  `import { expect, it } from "vitest"; ${head} it("finds none", async () => { expect(await ${value}).toBe("missing"); });`;

const FILES = {
  "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
  "relative.test.ts": expecting(fails('[".", "src", "value.ts"].join("/")')),
  "absolute.test.ts": expecting(fails('[import.meta.dirname, "src", "value"].join("/")')),
  "url.test.ts": expecting(fails('new URL("./src/value.ts", import.meta.url).href')),
  "root.test.ts": expecting(fails('["", "src", "value.ts"].join("/")')),
  "src/look.ts": `export const look = () => ${fails('[".", "value.ts"].join("/")')};`,
  "through.test.ts": expecting("look()", 'import { look } from "./src/look";'),
  "src/broken.ts": "export const broken = ;",
  "broken.test.ts": expecting(fails('[".", "src", "broken.ts"].join("/")')),
  "plain.test.ts": expecting('"missing"'),
};

describe.each(INSTALLS)("%s: an import that finds no file (032-609)", SLOW, (install) => {
  it("is a read of every path that would resolve it, by the test that asked", async () => {
    const fx = await openFixture("basic", FILES, (root) => {
      const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(installed, join(root, "node_modules/vitest"));
      return createVitestAdapter({ root, observe: () => true });
    });
    const files = Object.keys(FILES).filter((path) => path.endsWith(".test.ts"));
    const report = await fx.adapter.run(
      files.map((path) => ref(path)),
      fx.runOptions(),
    );
    expect(report.results.map((r) => r.outcome)).toEqual(files.map(() => "pass"));
    const looked = (path: string) => {
      const seen = report.observed?.find((o) => o.testFile.path === path);
      return seen?.paths.filter((p) => p.startsWith("src/value")) ?? [];
    };
    for (const path of ["relative.test.ts", "url.test.ts", "root.test.ts", "through.test.ts"]) {
      expect.soft(looked(path), path).toContain("src/value.ts");
    }
    expect
      .soft(looked("absolute.test.ts"))
      .toEqual(expect.arrayContaining(["src/value", "src/value.ts", "src/value/index.ts"]));
    expect.soft(looked("plain.test.ts")).toEqual([]);
    // It is there, and failed for what it holds.
    expect.soft(looked("broken.test.ts")).toEqual([]);
    // The file itself is a read: the test sees another outcome once it is repaired (032-621).
    const broken = report.observed?.find((o) => o.testFile.path === "broken.test.ts");
    expect(broken?.paths.filter((p) => p.startsWith("src/broken"))).toEqual(["src/broken.ts"]);
    // Whoever keys the run learns which of them were missing (032-957).
    for (const { testFile, paths, absent } of report.observed ?? []) {
      const missing = paths.filter((p) => /^src\/(value|broken)/.test(p) && p !== "src/broken.ts");
      expect.soft(absent ?? [], testFile.path).toEqual(expect.arrayContaining(missing));
      expect.soft(absent ?? [], testFile.path).not.toContain("src/broken.ts");
    }
  });
});

/*
 * Row 032-621: no transform names the file that a computed import finds, and
 * the worker gets its code from Vite. With coverage off nothing else says so.
 */

const loads = (specifier: string, head = "") =>
  `import { expect, it } from "vitest"; ${head} it("loads", async () => { expect((await import(/* @vite-ignore */ ${specifier})).value).toBe(1); });`;

const LOADED = {
  "relative.test.ts": loads('[".", "lib", "value.ts"].join("/")'),
  "short.test.ts": loads('[".", "lib", "value"].join("/")'),
  "alias.test.ts": loads('["~lib", "value"].join("/")'),
  "query.test.ts": loads('[".", "lib", "value.ts?fresh"].join("/")'),
  "helper.ts":
    'export const load = () => import(/* @vite-ignore */ [".", "lib", "value"].join("/"));',
  "through.test.ts":
    'import { expect, it } from "vitest"; import { load } from "./helper"; it("loads", async () => { expect((await load()).value).toBe(1); });',
  "nested.test.ts": loads('[".", "nested.ts"].join("/")'),
  "nested.ts": `export const { value } = await import(/* @vite-ignore */ [".", "lib", "value"].join("/"));`,
  "actual.test.ts":
    'import { expect, it, vi } from "vitest"; it("loads", async () => { expect((await vi.importActual("./lib/value")).value).toBe(1); });',
  // The worker holds the module when the second import asks.
  "held.test.ts":
    'import { expect, it, vi } from "vitest"; it("loads", async () => { const name = "./lib/value"; expect((await import(/* @vite-ignore */ name)).value).toBe(1); expect((await vi.importActual(name)).value).toBe(1); });',
  "lib/value.ts": 'export { value } from "./deep";',
  "lib/deep.ts": "export const value = 1;",
  "named.test.ts":
    'import { expect, it } from "vitest"; import { value } from "./named"; it("loads", async () => { expect((await import("./named")).value).toBe(value); });',
  "named.ts": "export const value = 2;",
  "plain.test.ts":
    'import { expect, it } from "vitest"; it("adds", () => { expect(1 + 1).toBe(2); });',
};

describe.each(INSTALLS)("%s: an import that finds its file by a computed name", SLOW, (install) => {
  // Without isolation a file's load of a module that the worker holds asks nothing, so nothing
  // names it. Vitest orders the files by its last run: here the order stays as written.
  it.each([true, false])("is a load by the test that asked, isolate %s", async (isolate) => {
    const tests = Object.keys(LOADED).filter((path) => path.endsWith(".test.ts"));
    const files = {
      "vitest.config.ts": `import { basename } from "node:path"; import { BaseSequencer } from "vitest/node"; const order = ${JSON.stringify(tests)}; const at = (f) => order.indexOf(basename(f.moduleId)); class Written extends BaseSequencer { async sort(files) { return [...files].sort((a, b) => at(a) - at(b)); } } export default { resolve: { alias: { "~lib": import.meta.dirname + "/lib" } }, test: { isolate: ${isolate}, maxWorkers: ${isolate ? 4 : 1}, sequence: { sequencer: Written }, include: ["*.test.ts"] } };`,
      ...LOADED,
    };
    const fx = await openFixture("basic", files, (root) => {
      const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(installed, join(root, "node_modules/vitest"));
      return createVitestAdapter({ root, observe: () => true });
    });
    // The second run finds every module transformed already.
    for (const round of ["first", "again"]) {
      const report = await fx.adapter.run(
        tests.map((path) => ref(path)),
        fx.runOptions(),
      );
      expect(report.results.map((r) => [r.outcome, r.errors])).toEqual(
        tests.map(() => ["pass", []]),
      );
      const loaded = (path: string) => {
        const seen = report.observed?.find((o) => o.testFile.path === path);
        // What would take the import over is looked for, not there (032-886).
        const there = (p: string) => !p.endsWith(".snap") && existsSync(join(fx.root, p));
        expect.soft(seen?.modules ?? [], path).toEqual(seen?.paths.filter(there) ?? []);
        return seen?.modules ?? [];
      };
      const both = ["lib/deep.ts", "lib/value.ts"];
      for (const name of ["relative", "short", "alias", "query", "through", "actual", "held"]) {
        expect.soft(loaded(`${name}.test.ts`), `${name}, ${round}`).toEqual(both);
      }
      expect.soft(loaded("nested.test.ts"), round).toEqual([...both, "nested.ts"]);
      // Its transform names the file, so its closure holds it.
      expect.soft(loaded("named.test.ts"), round).toEqual([]);
      expect.soft(loaded("plain.test.ts"), round).toEqual([]);
    }
  });
});

/*
 * Row 032-886: which file a folder stands for is for its `package.json` to say,
 * and a file beside it, or another extension, can take the import over.
 */
const FOLDERS = {
  "vitest.config.ts":
    'export default { resolve: { alias: { "~lib": import.meta.dirname + "/lib" } }, test: { include: ["*.test.ts"] } };',
  "relative.test.ts": loads('[".", "lib", "box"].join("/")'),
  "root.test.ts": loads('["", "lib", "box"].join("/")'),
  "short.test.ts": loads('[".", "lib", "value"].join("/")'),
  "full.test.ts": loads('[".", "lib", "value.ts"].join("/")'),
  "named.test.ts":
    'import { expect, it } from "vitest"; import { value } from "./lib/box"; it("loads", () => { expect(value).toBe(1); });',
  "lib/box/index.ts": "export const value = 1;",
  "lib/value.ts": "export const value = 1;",
};

describe.each(INSTALLS)(
  "%s: an import of a folder by a computed name (032-886)",
  SLOW,
  (install) => {
    it("is a read of what decides which file it is", async () => {
      const fx = await openFixture("bare", FOLDERS, (root) => {
        const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(installed, join(root, "node_modules/vitest"));
        return createVitestAdapter({ root, observe: () => true });
      });
      const tests = Object.keys(FOLDERS).filter((path) => path.endsWith(".test.ts"));
      const report = await fx.adapter.run(
        tests.map((path) => ref(path)),
        fx.runOptions(),
      );
      expect(report.results.map((r) => r.outcome)).toEqual(tests.map(() => "pass"));
      const read = (name: string) => {
        const seen = report.observed?.find((o) => o.testFile.path === `${name}.test.ts`);
        return { modules: seen?.modules ?? [], paths: seen?.paths ?? [], absent: seen?.absent };
      };
      for (const name of ["relative", "root"]) {
        const { modules, paths, absent } = read(name);
        // The runner missed them (032-957).
        const missing = paths.filter((p) => p.startsWith("lib/") && p !== "lib/box/index.ts");
        expect.soft(absent, name).toEqual(expect.arrayContaining(missing));
        expect.soft(modules, name).toEqual(["lib/box/index.ts"]);
        expect
          .soft(paths, name)
          .toEqual(
            expect.arrayContaining(["lib/box/package.json", "lib/box.js", "lib/box/index.js"]),
          );
      }
      expect.soft(read("short").paths).toContain("lib/value.js");
      expect.soft(read("full").paths.filter((p) => p.startsWith("lib/"))).toEqual(["lib/value.ts"]);
      // Its closure names these.
      expect.soft(read("named").paths.filter((p) => p.startsWith("lib/"))).toEqual([]);
    });
  },
);

/*
 * Review of row 032-957. Vite answers a second import of a name from its cache of
 * the run, also when a file that takes the name over has come meanwhile. The test
 * passes with the old file. Unless the new one is a read, that pass stays.
 */
describe.each(INSTALLS)("%s: a file takes a name over between two tests", SLOW, (install) => {
  it.each([
    ["box", "box/index.mjs", "box.ts"],
    ["one", "one.ts", "one.mjs"],
  ])("is a read of the second test, which still got the old one: %s", async (name, old, taken) => {
    const load = `import(/* @vite-ignore */ [".", "lib", "${name}"].join("/"))`;
    const test = (after = "") =>
      `import { execFileSync } from "node:child_process"; import { expect, it } from "vitest"; it("loads the old one", async () => { expect((await ${load}).value).toBe(1); ${after} });`;
    // Not the test's own write, as when somebody saves the file.
    const save = `execFileSync("/bin/sh", ["-c", "echo 'export const value = 2;' > lib/${taken}"], { cwd: import.meta.dirname });`;
    const files = {
      "vitest.config.ts":
        'import { BaseSequencer } from "vitest/node"; class Named extends BaseSequencer { async sort(files) { return [...files].sort((a, b) => (a.moduleId < b.moduleId ? -1 : 1)); } } export default { test: { fileParallelism: false, sequence: { sequencer: Named }, include: ["*.test.ts"] } };',
      [`lib/${old}`]: "export const value = 1;",
      "a.test.ts": test(save),
      "b.test.ts": test(),
    };
    const fx = await openFixture("basic", files, (root) => {
      const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
      mkdirSync(join(root, "node_modules"), { recursive: true });
      symlinkSync(installed, join(root, "node_modules/vitest"));
      return createVitestAdapter({ root, observe: () => true });
    });
    const report = await fx.adapter.run([ref("a.test.ts"), ref("b.test.ts")], fx.runOptions());
    expect(report.results.map((r) => [r.outcome, r.errors])).toEqual([
      ["pass", []],
      ["pass", []],
    ]);
    const second = report.observed?.find((o) => o.testFile.path === "b.test.ts");
    expect(second?.paths).toContain(`lib/${taken}`);
    expect(second?.absent ?? []).not.toContain(`lib/${taken}`);
  });
});

/*
 * Row 032-1337. Vite looks for an absolute path below the project's root too, so a failed import
 * from a temporary folder names paths of the project that nobody meant. The run says what it did mean.
 */
describe.each(INSTALLS)("%s: an import that fails outside the project", SLOW, (install) => {
  it("names the path that it meant, for each test that reaches the import", async () => {
    const folder = mkdtempSync(join(realpathSync(tmpdir()), "squeal-1337-"));
    try {
      writeFileSync(join(folder, "broken.mjs"), "export default (;");
      symlinkSync(".", join(folder, "via"));
      const meant = ["broken.mjs", "none.mjs", "none/deep.mjs", "via/broken.mjs", "via"];
      const asks = (paths: readonly string[]) =>
        `import { expect, it } from "vitest"; import { look } from "./look"; it("finds none", async () => { for (const path of ${JSON.stringify(paths)}) expect(await look(path)).toBe("missing"); });`;
      const files = {
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
        "look.ts": `export const look = (path: string) => ${fails("path")};`,
        "asks.test.ts": asks([...meant.map((name) => join(folder, name)), "/gen-1337/m.mjs"]),
        "beside.test.ts":
          'import { expect, it } from "vitest"; import { look } from "./look"; it("loads", () => { expect(look).toBeTypeOf("function"); });',
        "plain.test.ts": asks([]).replace('import { look } from "./look";', "const look = String;"),
      };
      const fx = await openFixture("bare", files, (root) => {
        const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(installed, join(root, "node_modules/vitest"));
        return createVitestAdapter({ root, observe: () => true });
      });
      const tests = ["asks.test.ts", "beside.test.ts", "plain.test.ts"];
      const report = await fx.adapter.run(
        tests.map((path) => ref(path)),
        fx.runOptions(),
      );
      expect(report.results.map((r) => [r.outcome, r.errors])).toEqual(
        tests.map(() => ["pass", []]),
      );
      const row = (path: string) => report.observed?.find((o) => o.testFile.path === path);
      const all = meant.map((name) => join(folder, name)).sort();
      // No more of this name is there than in the project, so it can be meant for that.
      for (const path of ["asks.test.ts", "beside.test.ts"]) {
        expect.soft([...(row(path)?.sought ?? [])].sort(), path).toEqual(all);
        expect.soft(row(path)?.absent, path).toContain("gen-1337/m.mjs");
        // No module was loaded there.
        expect.soft(row(path)?.outside, path).toBeUndefined();
      }
      expect.soft(row("plain.test.ts")?.sought).toBeUndefined();
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});

/*
 * Row 032-1337, its review. The folder is outside, but a link in it leads to a file of the
 * project, and that file is why the import fails. Repaired, the import finds it.
 */
describe.each(INSTALLS)("%s: a failed import that a link leads back", SLOW, (install) => {
  it("is a read of the project's file, though the folder is gone after", async () => {
    const folder = mkdtempSync(join(realpathSync(tmpdir()), "squeal-1337-"));
    /** What the test makes in its folder `d`, with the project at `p`, and what it imports there. */
    const forms: Record<string, readonly [make: string, name: string, reads: readonly string[]]> = {
      file: ["ln(p + '/src/broken.mjs', d + '/i.mjs')", "i.mjs", ["src/broken.mjs"]],
      ending: ["ln(p + '/src/broken.mjs', d + '/i.mjs')", "i", ["src/broken.mjs"]],
      folder: ["ln(p + '/src', d + '/x')", "x/broken.mjs", ["src/broken.mjs"]],
      twice: ["ln(p + '/way.mjs', d + '/i.mjs')", "i.mjs", ["src/broken.mjs", "way.mjs"]],
      none: ["ln(p + '/src', d + '/x')", "x/none.mjs", ["src/none.mjs"]],
      above: [
        "ln(p + '/src', d + '/x'); put(d + '/i.mjs', 'import \"./x/broken.mjs\";')",
        "i.mjs",
        ["src/broken.mjs"],
      ],
      misses: [
        "ln(p + '/src', d + '/x'); put(d + '/i.mjs', 'import \"./x/none.mjs\";')",
        "i.mjs",
        ["src/none.mjs"],
      ],
    };
    const test = ([make, name]: readonly [string, string, unknown]) =>
      `import { mkdtempSync, rmSync, symlinkSync as ln, writeFileSync as put } from "node:fs"; import { expect, it } from "vitest"; import { look } from "./look"; it("finds none", async () => { const p = import.meta.dirname; const d = mkdtempSync(${JSON.stringify(`${folder}/d-`)}); ${make}; const found = await look(d + "/${name}"); rmSync(d, { recursive: true }); expect(found).toBe("missing"); });`;
    try {
      const files = {
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
        "look.ts": `export const look = (path: string) => ${fails("path")};`,
        "src/broken.mjs": "export default (;",
        ...Object.fromEntries(
          Object.entries(forms).map(([name, f]) => [`${name}.test.ts`, test(f)]),
        ),
      };
      const fx = await openFixture("bare", files, (root) => {
        const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(installed, join(root, "node_modules/vitest"));
        symlinkSync("src/broken.mjs", join(root, "way.mjs"));
        return createVitestAdapter({ root, observe: () => true });
      });
      for (const [name, [, , reads]] of Object.entries(forms)) {
        const report = await fx.adapter.run([ref(`${name}.test.ts`)], fx.runOptions());
        expect(
          report.results.map((r) => [r.outcome, r.errors]),
          name,
        ).toEqual([["pass", []]]);
        const row = report.observed?.find((o) => o.testFile.path === `${name}.test.ts`);
        expect.soft(row?.paths, name).toEqual(expect.arrayContaining([...reads]));
      }
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
