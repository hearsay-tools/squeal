import type { Case } from "../../case.js";

/*
 * Row 032-882: the `package.json` of a folder that a literal `require` names
 * is in the closure, there or not. Row 032-1379: a name that is not resolved here,
 * as `#part`, can load anything, and a module asks the disk only for the relative ones.
 */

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
  {
    kind: "adapter:vitest",
    name: "a require of a name that leads anywhere, beside a relative one (row 032-1379)",
    why: "032-1379: the walks of a turn share what a transform says, and each asks the disk where a require leads; the closures equal the last release's",
    input: {
      files: {
        "package.json":
          '{ "name": "validity-folder", "private": true, "type": "module", "imports": { "#part": "./src/part.cjs" } }\n',
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
        "src/part.cjs": "",
        "src/file.cjs": "",
        "src/both.ts":
          'import { createRequire } from "node:module";\nconst require = createRequire(import.meta.url);\nexport const both = () => [require("#part"), require("./file.cjs"), require("node:path")];\n',
        "box.test.ts": `${asks("#part")}import "./src/both";\n`,
        "full.test.ts": `${asks("./src/file.cjs")}import "./src/both";\n`,
      },
      closures: TESTS,
      runs: [{ files: TESTS, touched: [], unwaited: true }],
    },
  },
];
