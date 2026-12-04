import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { readRepoFacts } from "../../../src/cli/setup/repo.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { initRepo } from "../../hash/git-repo.js";
import { cleanupFixtures, json, scratch } from "./fixture.js";

/*
 * Spec 005 D3 as amended 2026-12-04, row 005-145: with no daemon listing,
 * `setup --plan` asks the project's own Vitest for its test files and
 * projects, and reads the config as text only when that fails.
 */

afterEach(cleanupFixtures);

const NODE_MODULES = fileURLToPath(new URL("../../../node_modules", import.meta.url));

/**
 * A workspace whose root config names its exclude through a constant, which
 * the text reading cannot follow, and a sub-project whose tests are `*.e2e.ts`.
 */
function workspace(files: Readonly<Record<string, string>> = {}): AbsolutePath {
  const root = scratch("squeal-setup-vitest-list-");
  initRepo(root, {
    "package.json": json({ name: "ws", type: "module", devDependencies: { vitest: "^5.0.0" } }),
    ".gitignore": "node_modules\n",
    "vitest.config.ts": [
      `const EXCLUDE = ["test/fixtures/**", "**/node_modules/**"];`,
      `export default { test: { projects: [`,
      `  { test: { name: "unit", include: ["test/**/*.test.ts"], exclude: EXCLUDE } },`,
      `  "packages/*",`,
      `] } };`,
      "",
    ].join("\n"),
    "packages/app/package.json": json({ name: "app", type: "module" }),
    "packages/app/vitest.config.ts": `export default { test: { name: "app-e2e", include: ["test/**/*.e2e.ts"] } };\n`,
    "packages/app/test/flow.e2e.ts": "\n",
    "test/a.test.ts": "\n",
    "test/slow/b.test.ts": "\n",
    "test/fixtures/project/c.test.ts": "\n",
    ...files,
  });
  return root as AbsolutePath;
}

function withVitest(root: string): void {
  symlinkSync(NODE_MODULES, join(root, "node_modules"));
}

/** A stand-in `node_modules/.bin/vitest` that runs `script`. */
function fakeVitest(root: string, script: string): void {
  mkdirSync(join(root, "node_modules/.bin"), { recursive: true });
  const bin = join(root, "node_modules/.bin/vitest");
  writeFileSync(bin, `#!/bin/sh\n${script}\n`);
  chmodSync(bin, 0o755);
}

describe("readRepoFacts with the project's own Vitest (row 005-145)", () => {
  it("lists the workspace's files and projects, a constant exclude and a sub-project's *.e2e.ts included", async () => {
    const root = workspace();
    withVitest(root);
    const { testFiles } = await readRepoFacts(root);
    expect(testFiles).toEqual({
      source: "vitest",
      paths: ["packages/app/test/flow.e2e.ts", "test/a.test.ts", "test/slow/b.test.ts"],
      projects: ["app-e2e", "unit"],
      current: null,
      runs: null,
    });
  });

  it("drops what policy vitest.excludeProjects and vitest.exclude leave out", async () => {
    const root = workspace({
      "squeal.config.json": json({
        vitest: { excludeProjects: ["APP-*"], exclude: ["test/slow/**"] },
      }),
    });
    withVitest(root);
    const { testFiles } = await readRepoFacts(root);
    expect(testFiles).toMatchObject({
      source: "vitest",
      paths: ["test/a.test.ts"],
      projects: ["unit"],
    });
  });

  it("reads the config as text without node_modules, and names no projects", async () => {
    const root = workspace();
    const { testFiles } = await readRepoFacts(root);
    expect(testFiles.source).not.toBe("vitest");
    expect(testFiles.projects).toBeUndefined();
    // The text reading cannot follow `EXCLUDE` nor see the sub-project's `*.e2e.ts`.
    expect(testFiles.paths).toContain("test/fixtures/project/c.test.ts");
    expect(testFiles.paths).not.toContain("packages/app/test/flow.e2e.ts");
  });

  it.each([
    ["exits non-zero", `echo '[]'; exit 1`],
    ["prints no JSON", `echo 'No test files found'`],
    ["prints JSON of another shape", `echo '[{"name":"x"}]'`],
  ])("falls back to the text reading when vitest list %s", async (_, script) => {
    const root = workspace();
    fakeVitest(root, script);
    const { testFiles } = await readRepoFacts(root);
    expect(testFiles.source).not.toBe("vitest");
    expect(testFiles.paths).toContain("test/a.test.ts");
  });

  it("keeps only files inside the root, as POSIX paths, sorted and once each", async () => {
    const root = workspace();
    const listed = [
      { file: join(root, "test/a.test.ts"), projectName: "unit" },
      { file: join(root, "test/a.test.ts"), projectName: "unit" },
      { file: "/elsewhere/x.test.ts", projectName: "other" },
      { file: join(root, "lib/z.test.ts") },
    ];
    fakeVitest(root, `echo 'warning from a config'\ncat <<'JSON'\n${JSON.stringify(listed)}\nJSON`);
    const { testFiles } = await readRepoFacts(root);
    expect(testFiles).toMatchObject({
      source: "vitest",
      paths: ["lib/z.test.ts", "test/a.test.ts"],
      projects: ["unit"],
    });
  });
});
