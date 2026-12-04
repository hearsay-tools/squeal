import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { buildPlan } from "../../../src/cli/setup/plan.js";
import { readRepoFacts } from "../../../src/cli/setup/repo.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import type { AbsolutePath, RevisionNumber } from "../../../src/core/types/common.js";
import type { CheckKey } from "../../../src/core/types/keys.js";
import { cezarionShaped, cleanupFixtures, harnessEnv, json, squealShaped } from "./fixture.js";

/*
 * Spec 005 D3 "Slow tests and build-output tests" (row 005-70), steps 1 and
 * 2: a group whose test files name a build output is an exclude candidate,
 * proposed for its runner's `exclude` with that evidence, never as a slow glob.
 */

afterEach(cleanupFixtures);

const plan = (root: string) => buildPlan(root, { env: harnessEnv() });

const PACKAGE = { name: "test:package", cwd: "packages/cezar", include: ["test/e2e/*.test.ts"] };

/** The store rows a daemon writes when it lists each `[project, path]` (row 005-80). */
function listedByDaemon(root: string, listed: readonly (readonly [string, string])[]): void {
  const store = openStore(join(root, ".git"), { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`open failed: ${JSON.stringify(store)}`);
  try {
    store.testFileKeys.upsertMany(
      listed.map(([project, path]) => ({
        worktreeId: worktreeIdFor(root),
        testFile: { project, path: path as never },
        key: `key-${project}-${path}` as CheckKey,
        revision: 1 as RevisionNumber,
        pending: null,
      })),
    );
  } finally {
    store.close();
  }
}

/** This repository's shape, its e2e tests spawning only the gitignored root `dist`. */
function spawnsDist(): string {
  const root = squealShaped({
    "squeal.config.json": json({}),
    "test/e2e/plugin-copy.test.ts": `spawn("node", ["../../dist/cli/squeal.mjs"]);\n`,
    "test/e2e/shipped-plugin.test.ts": `spawn("node", ["../../dist/cli/squeal.mjs", "--version"]);\n`,
  });
  mkdirSync(join(root, "dist/cli"), { recursive: true });
  writeFileSync(join(root, "dist/cli/squeal.mjs"), "\n");
  return root;
}

describe("the plan's exclude candidates", () => {
  it("proposes vitest.exclude for a test/e2e that spawns a gitignored dist file", async () => {
    const [group] = (await plan(spawnsDist())).slow.groups;
    expect(group?.exclude).toEqual({
      globs: ["test/e2e/**"],
      into: [{ runner: "vitest", glob: "test/e2e/**" }],
      kept: [],
    });
    expect(
      group?.buildOutputs?.map((o) => [o.path, o.ignored, o.evidence.map((e) => e.rule)]),
    ).toEqual([["dist", true, ["bin", "files", "build-script", "named"]]]);
    expect(group?.buildOutputs?.[0]?.evidence.at(-1)?.detail).toBe(
      'gitignored, named by 2 of 2 test files, such as "../../dist/cli/squeal.mjs"',
    );
  });

  it("finds a committed bundle a gitignore rule names, as this repository's plugins/*/dist", async () => {
    const [group] = (await plan(squealShaped())).slow.groups;
    // Wave 13 B1: shipped-plugin names none of it, so plugin-copy alone, by path.
    expect(group?.exclude?.globs).toEqual(["test/e2e/plugin-copy.test.ts"]);
    expect(group?.buildOutputs?.map((o) => o.path)).toEqual(["plugins/codex/dist"]);
  });

  it("proposes nothing for a group that names no build output", async () => {
    const root = squealShaped({
      "test/e2e/plugin-copy.test.ts": `const a = "src/cli/index.ts";\n`,
      "test/e2e/shipped-plugin.test.ts": "\n",
    });
    const [group] = (await plan(root)).slow.groups;
    expect(group?.exclude).toBeNull();
    expect(group?.buildOutputs).toEqual([]);
    expect(group?.defaultSlow).toBe(true);
  });

  it("takes a directory the manifest alone names as no evidence: main can name sources", async () => {
    const root = squealShaped({
      "package.json": json({ name: "x", main: "lib/index.js", devDependencies: { vitest: "^3" } }),
      "lib/index.js": "\n",
      "test/e2e/plugin-copy.test.ts": `import("../../lib/index.js");\n`,
      "test/e2e/shipped-plugin.test.ts": "\n",
    });
    expect((await plan(root)).slow.groups[0]?.exclude).toBeNull();
  });

  // 005 D3 as amended 2026-12-04: Vitest's defaults select the node:test files too, a guess.
  it("cezarion's shape: the e2e group goes in its node:test project's exclude, not vitest.exclude", async () => {
    const root = cezarionShaped({
      "squeal.config.json": json({
        nodeTest: [PACKAGE],
      }),
    });
    const groups = (await plan(root)).slow.groups;
    expect(groups.map((g) => [g.dir, g.exclude?.into ?? null])).toEqual([
      [
        "packages/cezar/test/e2e",
        [{ runner: "nodeTest", project: "test:package", glob: "test/e2e/**" }],
      ],
    ]);
    expect(groups[0]?.buildOutputs?.map((o) => o.path)).toEqual([
      "packages/cezar/dist",
      "packages/cezar/web/dist",
    ]);
  });

  // Review wave-39 B3: a store row names its runner by its project; the source label proves none.
  const UPDATE = "packages/cezar/test/e2e/update.test.ts";
  const NODE_TEST_TARGET = { runner: "nodeTest", project: "test:package", glob: "test/e2e/**" };

  it("cezarion's shape: a daemon's node:test row alone puts no node:test file in vitest.exclude", async () => {
    const root = cezarionShaped({ "squeal.config.json": json({ nodeTest: [PACKAGE] }) });
    listedByDaemon(root, [["test:package", UPDATE]]);
    const { testFiles } = await readRepoFacts(root as AbsolutePath);
    expect(testFiles).toMatchObject({ source: "store", paths: [UPDATE], runs: 1 });
    const groups = (await plan(root)).slow.groups;
    expect(groups[0]?.exclude?.into).toEqual([NODE_TEST_TARGET]);
  });

  it("cezarion's shape: a file a daemon listed for Vitest and node:test goes in both excludes", async () => {
    const root = cezarionShaped({ "squeal.config.json": json({ nodeTest: [PACKAGE] }) });
    listedByDaemon(root, [
      ["test:package", UPDATE],
      ["", UPDATE],
    ]);
    const groups = (await plan(root)).slow.groups;
    expect(groups[0]?.exclude?.into).toEqual([
      { runner: "vitest", glob: "packages/cezar/test/e2e/**" },
      NODE_TEST_TARGET,
    ]);
  });

  // 005 D3 as amended 2026-12-04, 019 D1: a `checks` group already says when its files run.
  it("cezarion's shape: a checks group over the node:test project leaves no candidate to exclude", async () => {
    const root = cezarionShaped({
      "squeal.config.json": json({
        nodeTest: [PACKAGE],
        checks: [{ name: "package", runner: "nodeTest", project: "test:package", at: "stop" }],
      }),
    });
    expect((await plan(root)).slow.groups).toEqual([]);
  });
});
