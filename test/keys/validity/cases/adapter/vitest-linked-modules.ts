import type { Case } from "../../case.js";

/*
 * Row 032-603: a worktree whose `node_modules` is a link to another folder's install. Vite names
 * the packages behind it by their real paths, outside the worktree. The candidate takes each back
 * to the link, so the closure and the environment name the package, as in the worktree the link
 * leads to; the last release named none of them. A file outside that no link leads to stays out.
 */

const TEST = { project: "", path: "app/a.test.ts" };

export const VITEST_LINKED_MODULES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "packages behind a node_modules that is a link (row 032-603)",
    why: "032-603: the closure names a package behind a linked node_modules and the one a config names; keys differ (a re-key), the run stores alike",
    input: {
      files: {
        "package.json": '{ "name": "validity-linked", "private": true, "type": "module" }\n',
        "vitest.config.ts":
          'export default { test: { include: ["app/*.test.ts"], snapshotSerializers: ["printer"] } };\n',
        "app/a.test.ts": [
          'import { existsSync, writeFileSync } from "node:fs";',
          'import { setTimeout as delay } from "node:timers/promises";',
          'import { expect, it } from "vitest";',
          'import { dep } from "dep";',
          'it("holds", async () => {',
          '  writeFileSync($STARTED, "");',
          "  while (existsSync($HOLD)) await delay(20);",
          "  expect(dep).toBe(1);",
          "}, 120_000);",
          "",
        ].join("\n"),
      },
      linkedInstall: {
        "dep/package.json": '{ "name": "dep", "type": "module", "main": "index.js" }\n',
        "dep/index.js": "export const dep = 1;\n",
        "printer/package.json": '{ "name": "printer", "type": "module", "main": "index.js" }\n',
        "printer/index.js":
          "export default { test: () => false, serialize: (value) => String(value) };\n",
      },
      environment: true,
      closures: [TEST],
      runs: [{ files: [TEST], touched: [] }],
    },
  },
];
