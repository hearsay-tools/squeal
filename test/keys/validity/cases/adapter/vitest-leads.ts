import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case, VitestInput } from "../../case.js";

/*
 * Row 032-718: a running Vitest asks for its imports again when files come or
 * go, whatever their names. Until then the first of two `tsconfig` targets
 * could come and `@/part` stayed at the second. Such a project's environment
 * has a mark. An alias for a folder or a package has none, and there nothing
 * may move.
 */
const ref = (path: string): TestFileRef => ({ project: "", path });
const TESTS = ["part", "late", "beside"].map((name) => ref(`test/${name}.test.ts`));
const which = (name: string) => `export const which = "${name}";\n`;

/** Passes when `from` means `name`. */
const uses = (from: string, name: string) =>
  `import { expect, it } from "vitest";
const which = await import("${from}").then((m) => m.which, () => "none");
it("a", () => expect(which).toBe("${name}"));
`;
const files = (resolve: string, part: string) => ({
  "package.json": '{ "name": "validity-leads", "private": true, "type": "module" }\n',
  "vitest.config.ts": `export default { resolve: { ${resolve} }, test: { include: ["test/*.test.ts"] } };\n`,
  "tsconfig.json": '{ "compilerOptions": { "paths": { "@/*": ["./near/*", "./src/*"] } } }\n',
  "near/part.ts": which("near"),
  "src/part.ts": which("src"),
  "src/beside.ts": which("src"),
  "test/part.test.ts": uses("@/part", part),
  "test/late.test.ts": uses("@/late", "late"),
  "test/beside.test.ts": uses("../src/beside", "src"),
});
const input = (more: Partial<VitestInput> & Pick<VitestInput, "files">): VitestInput => ({
  closures: TESTS,
  environment: true,
  runs: [{ files: TESTS, touched: [], unwaited: true }],
  ...more,
});

export const VITEST_LEADS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "files come and go in a project with an alias for a folder (row 032-718)",
    why: "032-718: each import is asked for again, and leads where the last release has it; the closures, the runs and the environment equal its own",
    input: input({
      files: files('alias: { "@": import.meta.dirname + "/src", "~node": "node:path" }', "src"),
      closuresAfter: {
        edits: [
          { path: "src/late.ts", text: which("late") },
          { path: "near/part.ts", text: null },
          { path: "near/part.ts", text: which("near") },
        ],
        closures: TESTS,
      },
    }),
  },
  {
    kind: "adapter:vitest",
    name: "the first of two tsconfig targets goes and comes again (row 032-718)",
    why: "032-718: back at the tree it began with, a daemon knows the key it had there; the last release's running Vitest still means the second target and stores a wrong result under it, so the environment has a mark",
    input: input({
      files: { ...files("tsconfigPaths: true", "near"), "src/late.ts": which("late") },
      thereAndBack: [
        { path: "near/part.ts", text: null },
        { path: "near/part.ts", text: which("near") },
      ],
    }),
  },
];
