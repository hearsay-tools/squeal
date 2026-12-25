import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case, VitestInput } from "../../case.js";

/*
 * Row 032-700: a file that comes or goes makes every import that can mean it
 * resolve again. Until then only the last extension of its name was taken
 * off, so with `.web.ts` before `.ts` in `resolve.extensions` a new
 * `part.web.ts` left `./part` at `part.ts` on an adapter that runs.
 *
 * In a project without such an extension nothing may move: the closures, the
 * runs and the affected files equal the last release's. With one, the closure
 * after the add names another file, so the check has another key and finds no
 * result of the last release. Once the file is gone again the closure is the
 * old one, and what a run stores under that key equals the last release's.
 * One test file never parses, so the adapter's own walk answers beside
 * Vitest's.
 */

const ref = (path: string): TestFileRef => ({ project: "", path });
const TESTS = ["part", "late", "old", "back"].map((name) => ref(`test/${name}.test.ts`));

/** Each test imports `./<name>` through a module, and fails unless it means `<name>.web.ts`. */
const uses = (name: string) => ({
  [`src/uses-${name}.ts`]: `export { which } from "./${name}";\n`,
  [`test/${name}.test.ts`]: [
    'import { expect, it } from "vitest";',
    `import { which } from "../src/uses-${name}.ts";`,
    `it("${name}", () => expect(which).toBe("web"));`,
    "",
  ].join("\n"),
});
const which = (name: string) => `export const which = "${name}";\n`;

/** `gone` and `first` are the ones a case deletes: nothing is left for `./old`, `back.ts` for `./back`. */
const files = (resolve: string, gone: string, first: string) => ({
  "package.json": '{ "name": "validity-extensions", "private": true, "type": "module" }\n',
  "vitest.config.ts": `export default { ${resolve}test: { include: ["test/*.test.ts"] } };\n`,
  ...uses("part"),
  ...uses("late"),
  ...uses("old"),
  ...uses("back"),
  "src/part.ts": which("part"),
  [`src/${gone}`]: which("web"),
  "src/back.ts": which("back"),
  [`src/${first}`]: which("web"),
  "src/nobody.ts": "export {};\n",
  "test/broken.test.ts": "import {\n",
});
const WEB = 'resolve: { extensions: [".web.ts", ".ts", ".js"] }, ';

const input = (
  before: Readonly<Record<string, string>>,
  edits: NonNullable<VitestInput["closuresAfter"]>["edits"],
): VitestInput => ({
  files: before,
  closures: TESTS,
  closuresAfter: { edits, closures: TESTS },
  environment: true,
  affected: [...new Set(edits.map((e) => e.path)), "src/part.ts", "src/nobody.ts"],
  runs: [{ files: TESTS, touched: [], unwaited: true }],
});

export const VITEST_EXTENSIONS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "files come and go in a project with the usual extensions (row 032-700)",
    why: "032-700: more names can be meant by an import, but none by a usual name; the closures and the runs equal the last release's, also beside a file called part.web.ts",
    input: input(files("", "old.ts", "back.js"), [
      { path: "src/late.ts", text: which("web") },
      { path: "src/part.web.ts", text: which("web") },
      { path: "src/old.ts", text: null },
      { path: "src/back.js", text: null },
    ]),
  },
  {
    kind: "adapter:vitest",
    name: "a file with an extension of two parts comes, and others go (row 032-700)",
    why: "032-700: ./part means part.web.ts from then on; the last release keeps part.ts in the closure and runs it, so its result has another key",
    input: input(files(WEB, "old.web.ts", "back.web.ts"), [
      { path: "src/late.web.ts", text: which("web") },
      { path: "src/part.web.ts", text: which("web") },
      { path: "src/old.web.ts", text: null },
      { path: "src/back.web.ts", text: null },
    ]),
  },
  {
    kind: "adapter:vitest",
    name: "a file with an extension of two parts comes and goes again (row 032-700)",
    why: "032-700: the closure is the one from before, the key the last release stored a result under; the run stores the same there",
    input: input(files(WEB, "old.web.ts", "back.web.ts"), [
      { path: "src/part.web.ts", text: which("web") },
      { path: "src/part.web.ts", text: null },
    ]),
  },
  {
    kind: "adapter:vitest",
    name: "a file with an extension of two parts goes and comes again (row 032-700)",
    why: "032-700: back at the tree it began with, a daemon knows the key it had there; the last release's running Vitest still means part.ts and stores a wrong result under it, so the environment has a mark",
    input: {
      files: files(WEB, "old.web.ts", "back.web.ts"),
      environment: true,
      closures: TESTS,
      thereAndBack: [
        { path: "src/old.web.ts", text: null },
        { path: "src/back.web.ts", text: null },
        { path: "src/old.web.ts", text: which("web") },
        { path: "src/back.web.ts", text: which("web") },
      ],
      runs: [{ files: TESTS, touched: [], unwaited: true }],
    },
  },
];
