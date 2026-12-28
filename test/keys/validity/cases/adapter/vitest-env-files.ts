import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case, VitestInput } from "../../case.js";

/*
 * Row 032-1096: the env files that Vite loads are files of the environment.
 * Only those that are there: a project without any keeps what it had.
 */
const TEST: TestFileRef = { project: "", path: "value.test.ts" };
const input = (files: Readonly<Record<string, string>>): VitestInput => ({
  files: {
    "package.json": '{ "name": "validity-env", "private": true, "type": "module" }\n',
    "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
    [TEST.path]: `import { expect, it } from "vitest";
it("has the word", () => expect(import.meta.env.VITE_WORD ?? "none").toBeTruthy());
`,
    ...files,
  },
  closures: [TEST],
  environment: true,
  runs: [{ files: [TEST], touched: [], unwaited: true }],
});

export const VITEST_ENV_FILES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a hosted project with an unreadable production file (032-1096)",
    why: "The inactive file cannot prevent a run. Only the settings the host loaded and nobody read separately can stand through a write.",
    input: {
      ...input({
        ".env.production.local": "OTHER=1\n",
        ".env": "VITE_WORD=one\n",
        ".env.test": "TEST=1\n",
        ".env.test.local": "OPT=local\n",
        "vitest.config.ts": `import {join} from "node:path";
export default {
  plugins: [{name:"declare-env",configResolved(config) {
    config.configFileDependencies.push(join(config.root, ".env.test.local"));
  }}],
  test:{include:["*.test.ts"],globalSetup:"./setup.ts"}
};`,
        "setup.ts": `import {existsSync,writeFileSync} from "node:fs";
export default function() { existsSync(".env.local"); writeFileSync(".env", "VITE_WORD=one\\n"); }`,
        [TEST.path]: `import { expect, it } from "vitest";
import text from "./.env.test?raw";
it("loads the setting and the file", () => expect(text).toContain("TEST=1"));`,
      }),
      hostWithDeniedEnv: ".env.production.local",
      observe: true,
    },
  },
  {
    kind: "adapter:vitest",
    name: "a project without env files (row 032-1096)",
    why: "032-1096: the env files that could be there are named beside the environment and in no hash, so the key stays",
    input: input({}),
  },
  {
    kind: "adapter:vitest",
    name: "a project with env files (row 032-1096)",
    why: "032-1096: the last release did not name them, and an old pass stood after an edit of one; now each that is there is a file of the environment, so such a project runs once more",
    input: input({ ".env": "VITE_WORD=one\n", ".env.test.local": "VITE_WORD=two\n" }),
  },
  {
    kind: "adapter:vitest",
    name: "a configuration that sets variables, and an env file that comes (row 032-1096)",
    why: "032-1096: what an instance puts into the environment of its process is taken back before the next one, a new variable and one that was there; the files run as before",
    input: {
      ...input({
        "vitest.config.ts": `process.env.VALIDITY_NEW = "1";
process.env.PATH = \`\${process.env.PATH}:/validity\`;
export default { test: { include: ["*.test.ts"] } };
`,
      }),
      closuresAfter: { edits: [{ path: ".env", text: "VITE_WORD=one\n" }], closures: [TEST] },
    },
  },
];
