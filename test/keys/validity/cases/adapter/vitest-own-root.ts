import type { Case } from "../../case.js";

/* Row 032-898: an instance starts at the root its config sets, and only then has another environment. */

const TEST =
  'import { expect, it } from "vitest";\nimport value from "/value.txt?raw";\nit("loads", () => expect(value).toBe("app"));\n';

const own = (name: string, config: string): Case => {
  const tests = [{ project: "", path: "app/own.test.ts" }];
  return {
    kind: "adapter:vitest",
    name: `a config with its own root: ${name} (row 032-898)`,
    why: "032-898: the last release ran the file from the worktree; the environment names the root, so no equal key stands for another result",
    input: {
      observe: true,
      files: {
        "package.json": '{ "name": "validity-root", "private": true, "type": "module" }\n',
        "vitest.config.ts": config,
        "value.txt": "worktree",
        "app/value.txt": "app",
        "app/own.test.ts": TEST,
      },
      closures: tests,
      runs: [{ files: tests, touched: [], unwaited: true }],
    },
  };
};

/** Projects `one` and `two`, of which policy leaves `two` out; `filter` is the config's own. */
const excluding = (name: string, filter: string): Case => ({
  kind: "adapter:vitest",
  name: `a project that policy leaves out: ${name} (row 032-898)`,
  why: "032-898: the config is resolved before the instance the way the instance is, which moves no environment",
  input: {
    files: {
      "package.json": '{ "name": "validity-excluded", "private": true, "type": "module" }\n',
      "vitest.config.ts": `export default { test: { ${filter}projects: [{ test: { name: "one", include: ["*.test.ts"] } }, { test: { name: "two", include: ["*.test.ts"] } }] } };\n`,
      "own.test.ts": 'import { it } from "vitest";\nit("runs", () => {});\n',
    },
    excludeProjects: ["two"],
    runs: [{ files: [{ project: "one", path: "own.test.ts" }], touched: [], unwaited: true }],
  },
});

export const VITEST_OWN_ROOT: readonly Case[] = [
  own("root", 'export default { root: "app", test: { include: ["*.test.ts"] } };\n'),
  own("test.root", 'export default { test: { root: "app", include: ["*.test.ts"] } };\n'),
  excluding("no filter", ""),
  excluding("beside a filter", 'project: ["*"], '),
];
