import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path, { dirname, join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  compileTestGlob,
  compileTestPatterns,
  discoveryWithoutAbsolute,
  holdsAbsoluteOperand,
  readsAsInputGlob,
  type TestFileMatcher,
  vitestExcludes,
  withoutAbsoluteOperands,
} from "../../src/core/keys/test-patterns.js";
import type { ExportedTestPatterns } from "../../src/core/store/transfer-bundle.js";
import type { RelativePath } from "../../src/core/types/common.js";

/*
 * Spec 018 D36 (row 018-89): the shared test-file pattern compiler. The
 * discriminating check is Vitest's own list: a real `vitest list` over a
 * table of paths, beside the compiler's verdict on the same patterns.
 */

const VITEST = resolve(import.meta.dirname, "../../node_modules/vitest/vitest.mjs");
/** Vitest's default `include` and `exclude` (vitest 5.0.3 `defaults`). */
const DEFAULT_INCLUDE = ["**/*.{test,spec}.?(c|m)[jt]s?(x)"];
const DEFAULT_EXCLUDE = ["**/node_modules/**", "**/.git/**"];

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function matcher(patterns: ExportedTestPatterns): TestFileMatcher {
  const compiled = compileTestPatterns(patterns);
  if (typeof compiled !== "function") throw new Error(compiled.unsupported);
  return compiled;
}

/** The paths of `files` Vitest lists as test files with `config`, from a project of its own. */
function vitestList(files: readonly string[], config: string): string[] {
  const root = mkdtempSync(join(tmpdir(), "squeal-test-patterns-"));
  temps.push(root);
  for (const file of files) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), "");
  }
  writeFileSync(join(root, "package.json"), '{"name":"p","private":true,"type":"module"}\n');
  writeFileSync(join(root, "vitest.config.mjs"), `export default ${config};\n`);
  // Squeal's own variables and hooks stay out of the nested Vitest.
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      ([name]) => !name.startsWith("VITEST") && name !== "NODE_OPTIONS",
    ),
  );
  const out = execFileSync(process.execPath, [VITEST, "list", "--filesOnly"], {
    cwd: root,
    env,
    encoding: "utf8",
    timeout: 60_000,
  });
  return out
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .sort();
}

const TABLE = [
  // Matches: every extension the extglob takes, dotfiles and dot directories (tinyglobby `dot: true`).
  "a.test.ts",
  "a.spec.js",
  "src/b.test.mts",
  "src/b.test.cts",
  "src/c.test.cjsx",
  "src/c.test.mjsx",
  "src/d.spec.tsx",
  "src/d.spec.jsx",
  "src/e.test.mtsx",
  ".b.test.ts",
  ".test.ts",
  ".hidden/a.test.ts",
  "src/.h.spec.js",
  "deep/.dir/er/x.test.js",
  // Misses.
  "x.test.d.ts",
  "y.test.json",
  "z.test.jsxx",
  "w.test.mcts",
  "v.test.cmjs",
  "u.tests.ts",
  "test.ts",
  "a.test.ts.bak",
  "src/spec.js",
  // Default exclude.
  "node_modules/p/a.test.ts",
  "pkg/node_modules/q/b.test.ts",
];

describe("the compiler beside Vitest's own list (spec 018 D36)", () => {
  it("matches Vitest's default include and exclude on a table of paths", {
    timeout: 120_000,
  }, () => {
    const listed = vitestList(TABLE, "{ test: {} }");
    const match = matcher({
      include: DEFAULT_INCLUDE,
      exclude: vitestExcludes(DEFAULT_EXCLUDE),
      dot: true,
    });
    expect(TABLE.filter((p) => match(p as RelativePath)).sort()).toEqual(listed);
    // The table holds both sides of each rule.
    expect(listed).toContain(".hidden/a.test.ts");
    expect(listed).toContain("src/c.test.cjsx");
    expect(listed).not.toContain("x.test.d.ts");
  });

  it("matches Vitest's `dir`, extglob include and directory excludes", {
    timeout: 120_000,
  }, () => {
    const files = [
      "src/a.test.ts",
      "src/a.test.mts",
      "src/a.test.cts",
      "src/b.check.ts",
      "src/build/c.test.ts",
      "src/build/x/d.test.ts",
      "src/dist/e.test.ts",
      "src/dist.test.ts",
      "src/gen/f.test.ts",
      "src/gen/g/h.test.ts",
      "other/a.test.ts",
    ];
    const include = ["**/*.test.?(c|m)ts", "**/*.@(check).ts"];
    const exclude = ["build/*", "dist", "gen/"];
    const config = JSON.stringify({ test: { dir: "src", include, exclude } });
    const listed = vitestList(files, config);
    const match = matcher({ cwd: "src", include, exclude: vitestExcludes(exclude), dot: true });
    expect(files.filter((p) => match(p as RelativePath)).sort()).toEqual(listed);
    // `dist` drops the directory, not `dist.test.ts`; `build/*` drops `build/x/` and all below it.
    expect(listed).toEqual([
      "src/a.test.cts",
      "src/a.test.mts",
      "src/a.test.ts",
      "src/b.check.ts",
      "src/dist.test.ts",
    ]);
  });

  // Review 0.1.786 B1: Vitest reads a brace without a comma as literal text.
  it("refuses a brace without a comma, which Vitest lists as literal text, in include and exclude", {
    timeout: 120_000,
  }, () => {
    const files = ["a.test.ts", "foo.test.ts", "{foo}.test.ts"];
    const include = ["{foo}.test.ts"];
    expect(vitestList(files, JSON.stringify({ test: { include } }))).toEqual(["{foo}.test.ts"]);
    expect(compileTestPatterns({ include, dot: true })).toHaveProperty("unsupported");

    const exclude = ["{foo}.test.ts"];
    const config = JSON.stringify({ test: { include: ["**/*.test.ts"], exclude } });
    expect(vitestList(files, config)).toEqual(["a.test.ts", "foo.test.ts"]);
    const excluded = { include: ["**/*.test.ts"], exclude: vitestExcludes(exclude), dot: true };
    expect(compileTestPatterns(excluded)).toHaveProperty("unsupported");

    // Braces with a comma, and the group `@(..)` becomes, stay supported and match as Vitest lists.
    const groups = ["{a,foo}.test.ts", "@(foo).test.ts"];
    const listed = vitestList(files, JSON.stringify({ test: { include: groups } }));
    const match = matcher({ include: groups, dot: true });
    expect(files.filter((p) => match(p as RelativePath)).sort()).toEqual(listed);
    expect(listed).toEqual(["a.test.ts", "foo.test.ts"]);
  });
});

describe("dot: false (spec 018 D36)", () => {
  const globs = [
    "**/*.test.ts",
    "src/**/*.test.ts",
    "*.test.ts",
    "**/.config/*.test.ts",
    ".config/**",
    "**/?.test.ts",
    "{.a,b}/*.ts",
    "**",
  ];
  const paths = [
    "a.test.ts",
    ".a.test.ts",
    "src/a.test.ts",
    "src/.a.test.ts",
    ".hidden/a.test.ts",
    "src/.dir/a.test.ts",
    "src/deep/a.test.ts",
    ".config/x.test.ts",
    "pkg/.config/x.test.ts",
    ".config/deep/y.ts",
    "x.test.ts",
    ".a/x.ts",
    "b/x.ts",
    "b/.x.ts",
  ];

  it("agrees with Node's glob matcher, which skips dotfiles", () => {
    for (const glob of globs) {
      const compiled = compileTestGlob(glob, false);
      if (typeof compiled !== "function") throw new Error(compiled.unsupported);
      for (const p of paths) {
        expect(compiled(p), `${glob} on ${p}`).toBe(path.posix.matchesGlob(p, glob));
      }
    }
  });

  it("matches dotfiles with dot: true", () => {
    const match = matcher({ include: ["**/*.test.ts"], dot: true });
    expect(match(".hidden/a.test.ts" as RelativePath)).toBe(true);
    expect(
      matcher({ include: ["**/*.test.ts"], dot: false })(".hidden/a.test.ts" as RelativePath),
    ).toBe(false);
  });
});

describe("what the compiler refuses (spec 018 D36)", () => {
  it.each([
    "**/*.*(test).ts",
    "**/*.+(test).ts",
    "**/!(skip).test.ts",
    "a|b",
    "(a)",
    "\\*.ts",
    "/abs/**/*.test.ts",
    "C:/x/*.test.ts",
    "!**/skip/**",
    "../outside/*.test.ts",
    "a/../b.test.ts",
    "{1..3}.test.ts",
    "[[:alpha:]].test.ts",
    "?(a.test.ts",
    "{a,b.test.ts",
    "{foo}.test.ts",
    "src/{a,{b}}/*.test.ts",
    "{}.test.ts",
    // Review 0.1.786 B2: an absolute operand anywhere.
    "{/private/secret/*.test.ts,**/*.test.ts}",
    "!/private/secret/*.test.ts",
    "@(/private/x|y).test.ts",
    "{a,C:/x}/*.test.ts",
    "",
  ])("%j is unsupported", (glob) => {
    const compiled = compileTestPatterns({ include: [glob] });
    expect(typeof compiled).toBe("object");
    expect(compileTestPatterns({ include: ["**/*.ts"], exclude: [glob] })).toHaveProperty(
      "unsupported",
    );
  });

  it("tells a glob with an absolute operand anywhere, and leaves such globs out", () => {
    for (const glob of [
      "/abs/*.ts",
      "!/abs/*.ts",
      "{x,/abs}/*.ts",
      "@(a|/abs)",
      "\\\\server\\x",
      "{c:/x,y}",
    ]) {
      expect(holdsAbsoluteOperand(glob), glob).toBe(true);
    }
    for (const glob of ["**/*.{test,spec}.?(c|m)[jt]s?(x)", "a/{b,c}/d", "!**/skip/**"]) {
      expect(holdsAbsoluteOperand(glob), glob).toBe(false);
    }
    const patterns = {
      include: ["{/private/secret/*.test.ts,**/*.test.ts}", "src/*.test.ts"],
      exclude: ["!/private/secret/x.ts"],
      dot: true,
    };
    expect(withoutAbsoluteOperands(patterns)).toEqual({
      include: ["src/*.test.ts"],
      exclude: [],
      dot: true,
      unsupported: true,
    });
    expect(withoutAbsoluteOperands({ cwd: "/abs" as RelativePath, include: ["*.ts"] })).toBe(
      undefined,
    );
    expect(discoveryWithoutAbsolute(["packages/*", "{apps/*,/private/x}"])).toBeUndefined();
    expect(discoveryWithoutAbsolute(["packages/*"])).toEqual(["packages/*"]);
  });

  it("refuses patterns a runner marked unsupported", () => {
    expect(compileTestPatterns({ include: ["**/*.test.ts"], unsupported: true })).toHaveProperty(
      "unsupported",
    );
  });
});

describe("cwd and exclude (spec 018 D36)", () => {
  it("matches only below cwd, relative to it", () => {
    const match = matcher({ cwd: "packages/a" as RelativePath, include: ["test/*.test.ts"] });
    expect(match("packages/a/test/x.test.ts" as RelativePath)).toBe(true);
    expect(match("test/x.test.ts" as RelativePath)).toBe(false);
    expect(match("packages/ab/test/x.test.ts" as RelativePath)).toBe(false);
    expect(match("packages/a" as RelativePath)).toBe(false);
  });

  it("reads `./` and a trailing slash in cwd as Squeal's node:test cwd", () => {
    const match = matcher({ cwd: "./pkg/" as RelativePath, include: ["*.test.js"] });
    expect(match("pkg/x.test.js" as RelativePath)).toBe(true);
    expect(
      matcher({ cwd: "." as RelativePath, include: ["*.test.js"] })("x.test.js" as RelativePath),
    ).toBe(true);
  });

  it("excludes the files an exclude matches", () => {
    const match = matcher({ include: ["**/*.test.ts"], exclude: ["fixtures/**"] });
    expect(match("fixtures/a.test.ts" as RelativePath)).toBe(false);
    expect(match("src/a.test.ts" as RelativePath)).toBe(true);
  });

  it("writes Vitest's directory excludes as the path and everything below it", () => {
    expect(vitestExcludes(["dist", "gen/", "**/node_modules/**", "build/*"])).toEqual([
      "dist",
      "dist/**",
      "gen/**",
      "**/node_modules/**",
      "build/*",
      "build/*/**",
    ]);
  });

  it("tells which globs read as createInputMatcher reads them", () => {
    expect(readsAsInputGlob("test/**/*.test.{js,mjs}")).toBe(true);
    expect(readsAsInputGlob("[!a].test.js")).toBe(true);
    expect(readsAsInputGlob("**/*.test.?(c|m)js")).toBe(false);
    expect(readsAsInputGlob("[^a].test.js")).toBe(false);
    expect(readsAsInputGlob("a\\b.js")).toBe(false);
  });
});
