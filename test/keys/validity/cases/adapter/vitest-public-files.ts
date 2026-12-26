import type { Case } from "../../case.js";

/* Row 032-883: `/a.txt` names a file of the public folder when the root has none, there or not. */

const TESTS = ["there", "none"].map((name) => ({ project: "", path: `${name}.test.ts` }));
const asks = (url: string) =>
  `import { it } from "vitest";\nit("asks", () => import("${url}").catch(() => {}));\n`;

export const VITEST_PUBLIC_FILES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a file of the public folder, there or not (row 032-883)",
    why: "032-883: the closure names the public file that a URL stands for, so a key names more than the last release's and no equal key stands for another result",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-public", "private": true, "type": "module" }\n',
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "public/a.txt": "a",
        "there.test.ts": asks("/a.txt?raw"),
        "none.test.ts": asks("/b.txt?raw"),
      },
      closures: TESTS,
      closuresAfter: { edits: [{ path: "public/b.txt", text: "b" }], closures: TESTS },
      runs: [{ files: TESTS, touched: [], unwaited: true }],
    },
  },
];
