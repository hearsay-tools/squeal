import type { Case } from "../../case.js";

/*
 * Spec 026 D28.3 as amended 2026-12-03 (row 026-101): a dormant lookup keys
 * a runtime-selected file's stored closure tentatively and keeps the key
 * only on a hit. A is kept, C is put back, B is selected by no rule; each is
 * then walked, as the woken baseline walks it.
 */

const A = "test/a.test.ts";
const B = "test/outside.test.ts";
const C = "test/c.test.ts";
const DATA = ".runtime/port.json";

export const TENTATIVE: readonly Case[] = [
  {
    kind: "assemble",
    name: "tentative runtime keys: a hit kept, a miss put back, then the walk",
    why: "row 026-101: a dormant lookup's tentative key ends at the walk with the verified key",
    input: {
      files: {
        ".gitignore": ".runtime/\n",
        "squeal.config.json": JSON.stringify({
          runtimeFiles: [{ project: "", tests: [A, C], paths: [DATA] }],
        }),
        [A]: "// A\n",
        [B]: "// B\n",
        [C]: "// C\n",
        "src/a.ts": "// a\n",
        "setup.mjs": "// setup\n",
      },
      untracked: { [DATA]: "1234\n" },
      environment: {
        project: "",
        runnerName: "fixture",
        runnerVersion: "1",
        adapterVersion: "1",
        resolvedConfig: "{}",
        files: ["setup.mjs"],
      },
      closures: [
        { path: A, imports: ["src/a.ts"] },
        { path: B, imports: [] },
        { path: C, imports: [] },
      ],
      // Review 0.1.742 B1: an edit of the runtime file and of a path no rule selects, judged again.
      runtime: { tentative: { hits: [A], rejudged: [DATA, "src/a.ts"] } },
    },
  },
];
