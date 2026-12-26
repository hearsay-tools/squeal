import type { Case } from "../../case.js";

/* Row 032-880: a module from outside the worktree is told by its real path. */

export const OBSERVED_OUTSIDE: readonly Case[] = [
  {
    kind: "observe",
    name: "an import from outside the worktree",
    why: "032-880: the engine takes the result away for a module behind a link that leads outside; the store keeps no such name, so the harness lists it as wording",
    input: {
      files: { "test/outside.test.js": "// the test file the script works for\n" },
      testFile: "test/outside.test.js",
      script: [
        'const fs = require("node:fs");',
        'const file = require("node:path").resolve("../far.cjs");',
        'fs.writeFileSync(file, "");',
        "require(file);",
        'fs.readFileSync("test/outside.test.js");',
      ].join("\n"),
    },
  },
];
