import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { NodeTestProject, Policy } from "../../src/core/types/policy.js";
import { createNodeTestAdapter } from "../../src/runners/node-test/adapter.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05): a runner that stores no
 * walk (node:test) proves no stored list that names a path absent here, so
 * a lookup-only start walks that file instead of taking a hit at the key
 * the borrowed list gives. The real node:test adapter beside the Vitest
 * one, a real store and git.
 *
 * A ran `N` while `nt/test/helper.mjs` had no file (`N` imports it behind a
 * fallback, so it passes); B adds the helper and walks `N` last, so the
 * stored list names it. A starts again: the helper is absent here, and no
 * walk of B's is stored to say whether B resolved it.
 */

const P = "nt";
const N = `${P}/test/n.test.mjs`;
const HELPER = `${P}/test/helper.mjs`;
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };
const PROJECT: NodeTestProject = {
  name: P,
  cwd: P,
  node: process.execPath,
  argv: [],
  env: {},
  include: ["test/*.test.mjs"],
};

/** A start of `root` with the node:test project, and the node:test files it walked. */
async function started(root: string, commonDir: string, policy: Partial<Policy>) {
  const store = openRepoStore(commonDir);
  store.worktrees.upsert({
    id: worktreeIdFor(root),
    root,
    commonDir,
    isMain: root === realpathSync(join(commonDir, "..")),
    registeredAt: Date.now(),
    daemon: null,
  });
  const walked: string[] = [];
  const h = await openHarness(root, store, commonDir, {
    policy,
    parts: async (context) => {
      const adapter = await createNodeTestAdapter(PROJECT, {
        root: context.root,
        note: context.note,
      });
      const closure = adapter.closure.bind(adapter);
      adapter.closure = async (testFile) => {
        walked.push(testFile.path);
        return closure(testFile);
      };
      return [adapter];
    },
  });
  await h.scheduler.start();
  await h.quiet();
  return { h, walked };
}

describe("a node:test file keyed by another branch's list (row 011-487)", SLOW, () => {
  it("names a path absent here and stores no walk: walked at a lookup-only start", async () => {
    const repo = createRepo();
    const files: Record<string, string> = {
      [`${P}/package.json`]: '{ "type": "module" }\n',
      [N]:
        'import assert from "node:assert/strict";\nimport { test } from "node:test";\n\n' +
        'const mod = await import("./helper.mjs").catch(() => ({ y: 1 }));\n\n' +
        'test("y", () => assert.equal(mod.y, 1));\n',
    };
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(repo.main, path)), { recursive: true });
      writeFileSync(join(repo.main, path), text);
    }
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    const ref = { project: P, path: N };

    const a0 = await started(repo.main, repo.commonDir, RUN_MISSING);
    expect(a0.walked).toContain(N);
    const k0 = a0.h.store.testFileKeys.list(a0.h.worktreeId, [ref])[0]?.key ?? null;
    expect(k0).not.toBeNull();
    await a0.h.scheduler.close();

    const bRoot = addWorktree(repo.main, repo.dir, "b");
    writeFileSync(join(bRoot, HELPER), "export const y = 1;\n");
    git(bRoot, ["add", "-A"]);
    git(bRoot, ["commit", "-qm", "B: helper"]);
    const b = await started(bRoot, repo.commonDir, RUN_MISSING);
    expect(b.walked).toContain(N);
    const bList = b.h.store.testFiles.get(ref)?.closure.paths ?? [];
    expect(bList).toContain(HELPER);
    await b.h.scheduler.close();

    const a = await started(repo.main, repo.commonDir, LOOKUP_ONLY);
    expect(a.walked, "B's walk resolved the helper, absent here: walked").toEqual([N]);
    // Keyed from A's own walk: the list is A's now (its absent helper a candidate here).
    expect(a.h.store.testFiles.get(ref)?.updatedBy).toBe(a.h.worktreeId);
    await a.h.scheduler.close();

    // Row 011-490: A's own walk is stored, and it resolved nothing absent here.
    const again = await started(repo.main, repo.commonDir, LOOKUP_ONLY);
    expect(again.walked, "A's own list, proven by A's walk: not walked").toEqual([]);
  });

  it("a list the worktree wrote itself, naming an absent candidate: not walked again (row 011-490)", async () => {
    const repo = createRepo();
    const files: Record<string, string> = {
      [`${P}/package.json`]: '{ "type": "module" }\n',
      [N]:
        'import assert from "node:assert/strict";\nimport { test } from "node:test";\n' +
        'import { x } from "./x.mjs";\n\n' +
        'const mod = await import("./helper.mjs").catch(() => ({ y: 1 }));\n\n' +
        'test("y", () => assert.equal(mod.y + x, 2));\n',
      [`${P}/test/x.mjs`]: "export const x = 1;\n",
    };
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(repo.main, path)), { recursive: true });
      writeFileSync(join(repo.main, path), text);
    }
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    const ref = { project: P, path: N };

    const first = await started(repo.main, repo.commonDir, RUN_MISSING);
    expect(first.walked).toContain(N);
    const list = first.h.store.testFiles.get(ref)?.closure.paths ?? [];
    expect(list, "the absent helper is a candidate of A's list").toContain(HELPER);
    await first.h.scheduler.close();

    const second = await started(repo.main, repo.commonDir, LOOKUP_ONLY);
    expect(second.walked, "A's own list, proven by A's walk: not walked").toEqual([]);
  });
});
