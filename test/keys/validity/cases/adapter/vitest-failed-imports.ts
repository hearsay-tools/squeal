import type { Case } from "../../case.js";
import { HELD } from "./vitest-held.js";

/*
 * Row 032-609: an import that finds no file is a read of every path that
 * would resolve it, by the test files that reach the importer. The reads join
 * the file's key after the run, so what is stored under equal keys is alike.
 */

const missing = (specifiers: readonly string[], head = "") =>
  [
    'import { expect, test } from "vitest";',
    head,
    'test("finds none", async () => {',
    ...specifiers.map(
      (specifier) => `  await expect(import(/* @vite-ignore */ ${specifier})).rejects.toThrow();`,
    ),
    "});",
    "",
  ].join("\n");

export const VITEST_FAILED_IMPORTS: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "computed imports that find no file (row 032-609)",
    why: "032-609: relative, by URL and through a helper that two files import; the reads are no part of what the run stores",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-missing", "private": true, "type": "module" }\n',
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "plain.test.ts": missing([
          '["./gone", "ts"].join(".")',
          'new URL("./gone.ts", import.meta.url).href',
          '["file:", "", "elsewhere", "gone.ts"].join("/")',
        ]),
        "look.ts":
          'export const look = () => import(/* @vite-ignore */ ["./gone", "ts"].join("."));\n',
        "one.test.ts": missing(['["./gone", "js"].join(".")'], 'import "./look.ts";'),
        "two.test.ts": [
          'import { expect, test } from "vitest";',
          'import { look } from "./look.ts";',
          'test("finds none", () => expect(look()).rejects.toThrow());',
          "",
        ].join("\n"),
        "held.test.ts": HELD,
      },
      runs: [
        {
          files: ["held", "one", "plain", "two"].map((name) => ({
            project: "",
            path: `${name}.test.ts`,
          })),
          touched: [],
        },
      ],
    },
  },
];
