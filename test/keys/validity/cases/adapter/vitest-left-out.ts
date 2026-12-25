import type { Case } from "../../case.js";

/*
 * Row 032-583: the adapter tells why its listing left a file out: by `vitest.exclude`, or because
 * it is a typecheck file. The list and the count of the others equal the last release's.
 */

const TEST = 'import { it } from "vitest";\nit("runs", () => {});\n';

export const VITEST_LEFT_OUT: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a listing without an excluded file and two typecheck files (row 032-583)",
    why: "032-583: the candidate counts the files it leaves out by reason, the last release in one number; both list the same test file and leave out three",
    input: {
      files: {
        "package.json":
          '{ "name": "validity-vitest-left-out", "private": true, "type": "module" }\n',
        "vitest.config.ts": [
          "export default {",
          "  test: {",
          '    include: ["*.test.ts"],',
          '    typecheck: { enabled: true, include: ["*.test-d.ts"] },',
          "  },",
          "};",
          "",
        ].join("\n"),
        "a.test.ts": TEST,
        "b.test.ts": TEST,
        "c.test-d.ts": "export {};\n",
        "d.test-d.ts": "export {};\n",
      },
      exclude: ["b.test.ts"],
      listing: true,
      runs: [],
    },
  },
];
