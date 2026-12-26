import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-614: a tsconfig of any name that the configuration names, and the
 * files it extends, are files of the environment. The keys differ from the
 * last release's (a re-key), and the run stores alike.
 */

const files = (extended: string): Readonly<Record<string, string>> => ({
  "package.json": '{ "name": "validity-tsconfig", "private": true, "type": "module" }\n',
  "vitest.config.ts":
    'export default { tsconfig: "./named.json", test: { include: ["*.test.ts"] } };\n',
  "named.json": `{ "extends": ${extended} }\n`,
  "base.json": '{ "compilerOptions": { "target": "es2024" } }\n',
  "held.test.ts": HELD,
});
const HELD_FILE = [{ project: "", path: "held.test.ts" }];

export const VITEST_TSCONFIG: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a tsconfig that the configuration names (row 032-614)",
    why: "032-614: Vite 8.4 reads the aliases of this file and of its base, so an edit of either re-keys",
    input: {
      environment: true,
      files: files('"./base.json"'),
      runs: [{ files: HELD_FILE, touched: [] }],
    },
  },
  {
    kind: "adapter:vitest",
    name: "a tsconfig whose second base is not there (row 032-614)",
    why: "032-614: the file that appears there re-keys too; until then Vite loads no test file, which both trees store alike",
    input: {
      environment: true,
      files: files('["./base.json", "./gone.json"]'),
      runs: [{ files: HELD_FILE, touched: [], unwaited: true }],
    },
  },
];
