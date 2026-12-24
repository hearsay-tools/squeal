import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import type { ImportClosure } from "../../../src/runners/vitest/graph.js";
import { sourceLoads } from "../../../src/runners/vitest/loads.js";
import { closurePackages } from "../../../src/runners/vitest/packages.js";

const ROOT = "/w";
const paths = new WorktreePaths(ROOT);

const closure = (files: string[], extra: Partial<ImportClosure> = {}): ImportClosure => ({
  files: new Set(files),
  missing: new Set(),
  bare: new Map(),
  builtins: new Set(),
  rooted: new Set(),
  root: ROOT,
  ...extra,
});

describe("closurePackages (001-109)", () => {
  it("sends a file under node_modules in no package, such as Vite's pre-bundled deps, to the fallback (N4)", () => {
    const packages = closurePackages(
      closure(["/w/test/a.test.ts", "/w/node_modules/.vite/deps_ssr/ext.js"]),
      paths,
    );
    expect(packages.imports).toEqual([]);
    expect(packages.builtins).toEqual(["module"]);
  });

  it("looks a package entry up from the directory holding its node_modules", () => {
    const packages = closurePackages(
      closure([
        "/w/node_modules/@s/p/index.js",
        "/w/pkg/node_modules/ext/lib/a.js",
        "/x/node_modules/out/a.js",
      ]),
      paths,
    );
    expect(packages.imports).toEqual([
      { from: "", name: "@s/p" },
      { from: "pkg", name: "ext" },
    ]);
    expect(packages.builtins).toEqual([]);
  });

  it("names a package behind a node_modules that is a link, as in the worktree it leads to (032-603)", () => {
    const top = realpathSync(mkdtempSync(join(tmpdir(), "linked-modules-")));
    onTestFinished(() => rmSync(top, { recursive: true, force: true }));
    for (const dir of ["one/node_modules", "one/app/node_modules", "two/app/test", "x"]) {
      mkdirSync(join(top, dir), { recursive: true });
    }
    symlinkSync("../one/node_modules", join(top, "two/node_modules"));
    symlinkSync(join(top, "one/app/node_modules"), join(top, "two/app/node_modules"));
    const installed = [
      "node_modules/.pnpm/outer@1.0.0/node_modules/outer/index.js",
      "node_modules/p/package.json",
      "app/node_modules/own/index.js",
    ];
    const seen = (worktree: string) => {
      const files = installed.map((file) => join(top, "one", file));
      const outside = join(top, "x/node_modules/out/a.js");
      const root = join(top, worktree);
      const test = join(root, "app/test/a.test.ts");
      return closurePackages(closure([test, ...files, outside], { root }), new WorktreePaths(root));
    };
    expect(seen("two")).toEqual(seen("one"));
    expect(seen("two").imports).toEqual([
      { from: "node_modules/.pnpm/outer@1.0.0", name: "outer" },
      { from: "", name: "p", manifest: true },
      { from: "app", name: "own" },
    ]);
  });

  it("names a package that is a link to a folder outside the worktree (032-613)", () => {
    const top = realpathSync(mkdtempSync(join(tmpdir(), "linked-folder-")));
    onTestFinished(() => rmSync(top, { recursive: true, force: true }));
    for (const dir of ["lib/node_modules", "lib/inner", "s", "w/node_modules/@s", "w/in"]) {
      mkdirSync(join(top, dir), { recursive: true });
    }
    const root = join(top, "w");
    const link = (target: string, name: string) =>
      symlinkSync(target, join(root, "node_modules", name));
    link("../../lib", "lib");
    link(join(top, "lib/inner"), "inner");
    link("../../../s", "@s/p");
    link("../in", "in");
    link("../../gone", "gone");
    const seen = (...files: string[]) =>
      closurePackages(
        closure([join(root, "a.test.ts"), ...files.map((file) => join(top, file))], { root }),
        new WorktreePaths(root),
      ).imports;
    expect(seen("lib/src/a.js", "s/index.js", "w/in/index.js", "other/index.js")).toEqual([
      { from: "", name: "lib" },
      { from: "", name: "@s/p" },
    ]);
    expect(seen("lib/inner/index.js")).toEqual([{ from: "", name: "inner" }]);
    expect(seen("lib/node_modules/dep/index.js")).toEqual([
      { from: "node_modules/lib", name: "dep" },
    ]);
    // An install replaces the link.
    rmSync(join(root, "node_modules/lib"));
    link("../../s", "lib");
    expect(seen("lib/src/a.js")).toEqual([]);
  });

  it("marks an import of a package's own package.json, which loads no code (N2)", () => {
    const packages = closurePackages(closure(["/w/node_modules/@types/node/package.json"]), paths);
    expect(packages.imports).toEqual([{ from: "", name: "@types/node", manifest: true }]);
  });

  it("marks a bare read of a package's own package.json, as a require leaves it (wave-11d S1)", () => {
    const bare = new Map([["/w/test/a.test.ts", new Set(["@types/probe/package.json", "ext"])]]);
    const packages = closurePackages(closure([], { bare }), paths);
    expect(packages.imports).toEqual([
      { from: "test", name: "@types/probe", manifest: true },
      { from: "test", name: "ext" },
    ]);
  });

  it("looks a docblock's environment up from the project root (B1)", () => {
    const packages = closurePackages(
      closure([], { rooted: new Set(["vitest-environment-custom"]), root: "/w/app" }),
      paths,
    );
    expect(packages.imports).toEqual([{ from: "app", name: "vitest-environment-custom" }]);
  });
});

describe("sourceLoads (001-109, B1, B2)", () => {
  it("reports literal requires, and loads no specifier names", () => {
    expect(sourceLoads("const a = require(\"a\");\nconst b = require( '@s/b/sub' );\n")).toEqual({
      requires: ["a", "@s/b/sub"],
      unnamed: false,
      environment: null,
    });
    for (const source of [
      'require.resolve("x/data.json")',
      'import { createRequire } from "node:module";',
      'import.meta.resolve("tsx")',
      "require(name)",
      "require(`x`)",
      'require("a" + suffix)',
    ]) {
      expect(sourceLoads(source).unnamed, source).toBe(true);
    }
    for (const source of [
      "myrequire(name)",
      "const required = 1;",
      'import a from "a";',
      'require.resolve("./data.json")',
    ]) {
      expect(sourceLoads(source).unnamed, source).toBe(false);
    }
  });

  it("reports a require.resolve of a relative literal as a require, which names a file (wave-11d S3)", () => {
    expect(
      sourceLoads('require.resolve("./data.json");\nrequire.resolve("x/y");').requires,
    ).toEqual(["./data.json"]);
    expect(sourceLoads('require.resolve("./a", { paths: [dir] })').unnamed).toBe(true);
  });

  it("reads the environment a docblock names, as Vitest does", () => {
    // Split, so Vitest does not read these as this file's own docblock.
    const tag = (runner: string) => `@${runner}-environment`;
    expect(sourceLoads(`/**\n * ${tag("vitest")} happy-dom\n */`).environment).toBe("happy-dom");
    expect(sourceLoads(`// ${tag("jest")} custom`).environment).toBe("custom");
    expect(sourceLoads("// no docblock").environment).toBeNull();
  });
});
