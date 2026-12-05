import type { Case } from "../../case.js";

/*
 * Row 018-80: a dormant start keyed A and C from their stored lists, C,
 * selected by a runtime rule, tentatively and missed. A CI import then
 * stores an observed entry for A, and C's result: the worktree keys A with
 * the entry and C tentatively again, with no runner, and keeps C on its hit;
 * each is then walked, as the woken baseline walks it.
 */

const A = "test/a.test.ts";
const C = "test/c.test.ts";
const DATA = ".runtime/port.json";

export const DEFERRED_IMPORT: readonly Case[] = [
  {
    kind: "assemble",
    name: "an import's observed entries keyed with no runner while the keying is deferred",
    why: "row 018-80: a dormant worktree keys its files with an import's observed entries, and tries a runtime-selected miss again, as its start would",
    input: {
      files: {
        ".gitignore": ".runtime/\n",
        "squeal.config.json": JSON.stringify({
          observe: { runtimeInputs: true },
          runtimeFiles: [{ project: "", tests: [C], paths: [DATA] }],
        }),
        [A]: "// A\n",
        [C]: "// C\n",
        "src/a.ts": "// a\n",
        "data/read.json": "{}\n",
      },
      untracked: { [DATA]: "1234\n" },
      environment: {
        project: "",
        runnerName: "fixture",
        runnerVersion: "1",
        adapterVersion: "1",
        resolvedConfig: "{}",
        files: [],
      },
      closures: [
        { path: A, imports: ["src/a.ts"] },
        { path: C, imports: [] },
      ],
      runtime: { deferred: { observed: { [A]: ["data/read.json"] }, hits: [C] } },
    },
  },
];
