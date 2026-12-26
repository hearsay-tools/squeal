import type { Case } from "../../case.js";

/* Row 032-882: the `package.json` of a folder that a literal `require` names is in the closure, there or not. */

const asks = (specifier: string) =>
  `import { createRequire } from "node:module";\nimport { it } from "vitest";\nconst require = createRequire(import.meta.url);\nit("loads", () => void require("${specifier}"));\n`;

const TESTS = ["box", "full"].map((name) => ({ project: "", path: `${name}.test.ts` }));

export const VITEST_REQUIRED_FOLDER: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a required folder, its package.json there or not (row 032-882)",
    why: "032-882: the manifest says which file of the folder is loaded, so a key names more than the last release's and no equal key stands for another result",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-folder", "private": true, "type": "module" }\n',
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "src/package.json": '{ "type": "commonjs" }\n',
        "src/box/index.js": "",
        "src/full/package.json": '{ "main": "entry.js" }\n',
        "src/full/entry.js": "",
        "box.test.ts": asks("./src/box"),
        "full.test.ts": asks("./src/full"),
      },
      closures: TESTS,
      runs: [{ files: TESTS, touched: [], unwaited: true }],
    },
  },
];
