import type { Case } from "../../case.js";

/* Row 032-1329: a config that puts the temporary folder into the project, and what Vitest keeps there. */

const FILE = { project: "", path: "own.test.ts" };

export const VITEST_OWN_TEMPORARY: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a temporary folder inside the project (row 032-1329)",
    why: "032-1329: only Vitest's copies of modules, under random names there, are left out of what a worker's reads say; a thread copies nothing, so the reads of the test stay as before",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-temporary", "private": true, "type": "module" }\n',
        // The process that runs the case gets its own folder back.
        "vitest.config.ts": `const { TMPDIR } = process.env;
process.env.TMPDIR = import.meta.dirname + "/.tmp";
const buildEnd = () => {
  if (TMPDIR === undefined) delete process.env.TMPDIR;
  else process.env.TMPDIR = TMPDIR;
};
export default {
  plugins: [{ name: "temporary", buildEnd }],
  test: { include: ["*.test.ts"], pool: "threads" },
};
`,
        ".tmp/fixed/f": "x",
        "own.test.ts":
          'import { readFileSync } from "node:fs";\nimport { it } from "vitest";\nit("reads", () => void readFileSync(import.meta.dirname + "/.tmp/fixed/f"));\n',
      },
      closures: [FILE],
      runs: [{ files: [FILE], touched: [], unwaited: true }],
    },
  },
];
