import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RootFiles } from "./root-files.js";

/*
 * Row 032-15: the roots `generate.ts` computes the policy facts of. Each
 * case's `squeal.config.json` is written as given; `refs` are the test files
 * whose group, slowness and runner kind the line records.
 */

export interface FactsCase {
  readonly name: string;
  /** `squeal.config.json`'s value, written as JSON text; `undefined` for no file. */
  readonly config?: unknown;
  /** The file's text as is, for what `JSON.stringify` cannot write (a lone-surrogate escape). */
  readonly configText?: string;
  readonly files?: RootFiles;
  readonly refs: readonly TestFileRef[];
}

const ref = (project: string, path: string): TestFileRef => ({ project, path });
const VITEST_DEPS = JSON.stringify({ devDependencies: { vitest: "^4.0.0" } });

const node = (name: string, extra: object = {}) => ({
  name,
  include: ["test/**/*.test.js"],
  ...extra,
});
const py = (name: string, extra: object = {}) => ({ name, include: ["tests/test_*.py"], ...extra });
const jest = (name: string) => ({ name, config: "jest.config.js", include: ["**/*.spec.js"] });

export const CASES: readonly FactsCase[] = [
  {
    name: "no-config",
    refs: [ref("", "src/a.test.ts"), ref("web", "web/b.test.ts")],
  },
  {
    name: "no-checks-slow-include",
    config: { slow: { include: ["e2e/**", "**/*.slow.test.ts"] } },
    refs: [
      ref("", "e2e/login.test.ts"),
      ref("", "src/deep/x.slow.test.ts"),
      ref("", "src/a.test.ts"),
      ref("", "e2e"),
    ],
  },
  {
    name: "slow-by-project-every-kind",
    config: {
      nodeTest: [node("unit"), node("browser", { cwd: "packages/web/", slow: true })],
      pytest: [
        py("py-fast"),
        py("py-slow", { slow: true, include: ["../shared/**/test_*.py", "./x/*.py"] }),
      ],
      jest: [jest("legacy")],
      stop: { requireSlowSuite: true, slowWaitMs: 4_000_000, maxHolds: 3 },
      slow: { maxParallel: 2, quietMs: 1500 },
    },
    files: { "package.json": VITEST_DEPS },
    refs: [
      ref("unit", "test/a.test.js"),
      ref("browser", "packages/web/test/b.test.js"),
      ref("py-fast", "tests/test_a.py"),
      ref("py-slow", "tests/test_b.py"),
      ref("legacy", "src/c.spec.js"),
      ref("", "src/d.test.ts"),
    ],
  },
  {
    name: "checks-groups",
    config: {
      slow: { include: ["src/slow/**"] },
      nodeTest: [node("unit"), node("browser-node", { slow: true })],
      checks: [
        {
          name: "api",
          runner: "vitest",
          tests: ["src/api/**", "src/slow/api-*.test.ts"],
          at: "edit",
          quietMs: 2.5,
        },
        {
          name: "browser",
          runner: "vitest",
          project: "web",
          at: "pause",
          after: ["api"],
          description: "browser tests",
        },
        { name: "node-units", runner: "nodeTest", project: "unit", at: "stop" },
        {
          name: "wide",
          runner: "vitest",
          tests: ["src/**/*.test.ts"],
          at: "commit",
          after: ["api", "slow"],
        },
        { name: "style", lint: true, at: "edit" },
        { name: "manual", runner: "pytest", at: "manual" },
      ],
    },
    files: { "vitest.config.ts": "export default {};\n" },
    refs: [
      ref("", "src/api/a.test.ts"),
      ref("", "src/slow/api-b.test.ts"),
      ref("", "src/slow/c.test.ts"),
      ref("", "src/other/d.test.ts"),
      ref("", "e2e/e.spec.ts"),
      ref("web", "src/api/f.test.ts"),
      ref("web", "web/g.test.ts"),
      ref("unit", "test/h.test.js"),
      ref("browser-node", "test/i.test.js"),
      ref("", "src/slow/j.spec.ts"),
    ],
  },
  {
    name: "idle-requires-slow-suite",
    config: {
      slow: { include: ["e2e/**"], trigger: "idle", quietMs: 900 },
      stop: { requireSlowSuite: true, slowWaitMs: 4.5, maxHolds: 1e20 },
      runner: { timeoutMs: 1e20 },
      baseline: { onStart: "lookup-then-run-missing" },
      checks: [{ name: "fast", runner: "vitest", tests: ["src/**"], at: "edit" }],
    },
    refs: [ref("", "e2e/a.test.ts"), ref("", "src/b.test.ts"), ref("", "lib/c.test.ts")],
  },
  {
    name: "idle-pauses-only",
    configText:
      '{"slow":{"include":["e2e/**"],"trigger":"idle"},"stop":{"slowWaitMs":-0,"maxHolds":2},"runner":{"timeoutMs":null}}',
    refs: [ref("", "e2e/a.test.ts")],
  },
  {
    name: "continuous-requires-slow-suite",
    config: {
      slow: { include: ["e2e/**"], quietMs: 0.25 },
      stop: { requireSlowSuite: true, slowWaitMs: 0 },
    },
    refs: [ref("", "e2e/a.test.ts"), ref("", "src/b.test.ts")],
  },
  {
    name: "node-test-only-vitest-not-detected",
    config: { nodeTest: [node("unit", { slow: true })] },
    files: {
      "package.json": JSON.stringify({ dependencies: { vite: "1" } }),
      "vite.config.json": "{}",
    },
    refs: [ref("unit", "test/a.test.js"), ref("", "src/b.test.ts")],
  },
  {
    name: "node-test-vitest-config-mts",
    config: { nodeTest: [node("unit")], pytest: [py("py")] },
    files: { "vitest.workspace.mts": "" },
    refs: [ref("unit", "test/a.test.js"), ref("py", "tests/test_a.py"), ref("", "src/b.test.ts")],
  },
  {
    name: "node-test-vitest-config-directory",
    config: { nodeTest: [node("unit")] },
    files: { "vite.config.cjs": null, "package.json": "not json" },
    refs: [ref("unit", "test/a.test.js")],
  },
  {
    name: "jest-only",
    config: { jest: [jest("legacy")] },
    refs: [ref("legacy", "src/a.spec.js"), ref("", "src/b.test.ts")],
  },
  {
    name: "globs-classes-and-escapes",
    config: {
      slow: {
        include: [
          "cls/[abc].test.ts",
          "neg/[!a-c].test.ts",
          "caret/[^x].test.ts",
          "range/[0-9][0-9].test.ts",
          "dash/[a-].test.ts",
          "bracket/[]x].test.ts",
          "esc/a\\b[\\].test.ts",
          "dots/*.test.ts",
          "lit/(a)+{b,c{d,e}}$.test.ts",
          "q/?.test.ts",
          "astral/[😀].test.ts",
          "./rel/**",
          "**/.hidden/**",
        ],
      },
    },
    refs: [
      ref("", "cls/a.test.ts"),
      ref("", "cls/d.test.ts"),
      ref("", "neg/d.test.ts"),
      ref("", "neg/b.test.ts"),
      ref("", "neg//.test.ts"),
      ref("", "caret/y.test.ts"),
      ref("", "caret//.test.ts"),
      ref("", "caret/x.test.ts"),
      ref("", "range/42.test.ts"),
      ref("", "range/4a.test.ts"),
      ref("", "dash/-.test.ts"),
      ref("", "bracket/].test.ts"),
      ref("", "bracket/x.test.ts"),
      ref("", "esc/a\\b\\.test.ts"),
      ref("", "dots/.test.ts"),
      ref("", "dots/a.b.test.ts"),
      ref("", "dotsXa.test.ts"),
      ref("", "lit/(a)+ce$.test.ts"),
      ref("", "lit/(a)+cd$.test.ts"),
      ref("", "lit/a+cd.test.ts"),
      ref("", "q/😀.test.ts"),
      ref("", "q/é.test.ts"),
      ref("", "astral/😀.test.ts"),
      ref("", "rel/x/y.test.ts"),
      ref("", "a/.hidden/b.test.ts"),
      ref("", "line\nbreak.test.ts"),
    ],
  },
  {
    name: "globs-lone-surrogates",
    configText:
      '{"slow":{"include":["s/\\ud800*","s/[\\udc00-\\udfff]x.test.ts","t/??.test.ts"]},' +
      '"nodeTest":[{"name":"n\\ud800","include":["*.js"],"slow":true}]}',
    refs: [
      ref("", "s/😀x.test.ts"),
      ref("", "t/😀.test.ts"),
      ref("", "s/x.test.ts"),
      ref("n", "a.js"),
    ],
  },
  {
    name: "checks-bad-glob-left-out",
    config: {
      checks: [
        { name: "broken", runner: "vitest", tests: ["[z-a]"], at: "edit" },
        {
          name: "after-broken",
          runner: "vitest",
          tests: ["src/**"],
          at: "edit",
          after: ["broken"],
        },
        { name: "ok", runner: "vitest", tests: ["lib/**"], at: "pause" },
      ],
    },
    refs: [ref("", "src/a.test.ts"), ref("", "lib/b.test.ts")],
  },
];
