import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { checkKey } from "../../src/core/keys/check-key.js";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { listTrust, NO_WRITER_WALK } from "../../src/core/scheduler/proven-walks.js";
import { storeClosures } from "../../src/core/scheduler/revision.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { NodeTestProject, Policy } from "../../src/core/types/policy.js";
import type { FileImports } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { createNodeTestAdapter } from "../../src/runners/node-test/adapter.js";
import { createNodeTestGraph } from "../../src/runners/node-test/graph/index.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Row 011-489, review `reviews/wave-151.md` B1 and B2 (the reviewer's
 * probes, kept as regressions). A list's walk is recorded with the write
 * that stored the list: a list written since, even with equal paths, by a
 * release that records none or without a walk, ends the record (B1); a walk
 * the key already held from another writer proves nothing for the list (B2).
 * Equal paths are no proof: `nt/test/helper.mjs` is listed both as a
 * resolution candidate (absent) and as a resolved target (present).
 */

const P = "nt";
const N = `${P}/test/n.test.mjs`;
const HELPER = `${P}/test/helper.mjs`;
const REF: TestFileRef = { project: P, path: N } as TestFileRef;
const PROJECT: NodeTestProject = {
  name: P,
  cwd: P,
  node: process.execPath,
  argv: [],
  env: {},
  include: ["test/*.test.mjs"],
};

/** A start of `root`; `old` gives the node:test closure as releases before row 011-490 did (no walk). */
async function started(root: string, commonDir: string, policy: Partial<Policy>, old = false) {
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
        const got = await closure(testFile);
        if (old) delete (got as { imports?: unknown }).imports;
        return got;
      };
      return [adapter];
    },
  });
  await h.scheduler.start();
  await h.quiet();
  return { h, walked };
}

function write(root: string, files: Record<string, string>): void {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
}

/** `storeClosures` of `paths` at `key` by `by`, with `imports` or (`undefined`) no walk. */
function stored(
  store: Store,
  by: string,
  at: number,
  key: string,
  paths: readonly RelativePath[],
  imports?: readonly FileImports[],
): void {
  const closure = assembleClosure({ testFile: REF, paths }, []);
  const context = {
    store,
    worktreeId: by,
    now: () => at,
    keys: {
      index: { closure: () => closure, key: () => key, environment: () => "env" },
      keptClosure: () => undefined,
    },
  };
  const walk = imports === undefined ? {} : { imports };
  storeClosures(context as never, [REF], {
    closures: [{ testFile: REF, paths: closure.paths, ...walk }],
  });
}

function trustHere(store: Store, root: string) {
  const trust = listTrust({
    store,
    root,
    keys: { cache: { hashOf: () => undefined }, startTouched: new Set() },
  } as never);
  return trust(REF, store.testFiles.get(REF)?.closure.paths ?? []);
}

describe("the recorded writing walk (row 011-489, review wave-151)", SLOW, () => {
  it("B1: an earlier release rewrites an equal list after resolving the helper; A walks N", async () => {
    const repo = createRepo();
    write(repo.main, {
      [`${P}/package.json`]: '{ "type": "module" }\n',
      [`${P}/test/package.json`]: '{ "type": "module" }\n',
      [N]:
        'import assert from "node:assert/strict";\nimport { test } from "node:test";\n\n' +
        'const mod = await import("./helper.mjs").catch(() => ({ y: 1 }));\n\n' +
        'test("y", () => assert.equal(mod.y, 1));\n',
    });
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    const a0 = await started(repo.main, repo.commonDir, RUN_MISSING);
    const list0 = a0.h.store.testFiles.get(REF)?.closure.paths;
    expect(list0).toContain(HELPER);
    const record = connectionOf(a0.h.store).get("SELECT key FROM test_file_list_walks");
    expect(record, "A's walk is recorded with its list").not.toBeNull();
    await a0.h.scheduler.close();

    const bRoot = addWorktree(repo.main, repo.dir, "b");
    write(bRoot, { [HELPER]: "export const y = 1;\n" });
    git(bRoot, ["add", "-A"]);
    git(bRoot, ["commit", "-qm", "B: helper"]);
    const b = await started(bRoot, repo.commonDir, RUN_MISSING, true);
    expect(b.h.store.testFiles.get(REF)?.closure.paths, "the same paths").toEqual(list0);
    expect(b.h.store.testFiles.get(REF)?.updatedBy).toBe(b.h.worktreeId);
    await b.h.scheduler.close();

    const a = await started(repo.main, repo.commonDir, { baseline: { onStart: "lookup-only" } });
    expect(a.walked, "B resolved the helper, absent here: A walks N").toEqual([N]);
    await a.h.scheduler.close();
  });

  it("B1: an equal list rewritten with no walk, by an older connection or this release, is not proven", async () => {
    const repo = createRepo();
    write(repo.main, {
      [`${P}/package.json`]: '{ "type": "module" }\n',
      [`${P}/test/package.json`]: '{ "type": "module" }\n',
      [N]: 'await import("./helper.mjs").catch(() => null);\n',
    });
    const graph = () =>
      createNodeTestGraph({ root: repo.main, cwd: join(repo.main, P), argv: [], testFiles: [N] });
    const before = await graph();
    const missing = assembleClosure({ testFile: REF, paths: before.closure(N).paths }, []);
    // The older connection opens before the newer one makes the table mid-session.
    const older = openRepoStore(repo.commonDir);
    older.testFiles.put({
      testFile: REF,
      closure: missing,
      updatedAt: 0 as never,
      updatedBy: "B" as never,
    });
    const store = openRepoStore(repo.commonDir);
    stored(store, "A", 1, "k0", missing.paths, before.imports(N));
    expect(trustHere(store, repo.main)).toBeNull();

    write(repo.main, { [HELPER]: "export const x = 1;\n" });
    const after = await graph();
    const resolved = assembleClosure({ testFile: REF, paths: after.closure(N).paths }, []);
    expect(resolved.paths).toEqual(missing.paths);
    expect(after.imports(N).find((entry) => entry.path === N)?.dynamic).toContain(HELPER);
    rmSync(join(repo.main, HELPER));

    // An earlier release's write of the same row, on the connection opened first.
    older.testFiles.put({
      testFile: REF,
      closure: resolved,
      updatedAt: 2 as never,
      updatedBy: "B" as never,
    });
    expect(trustHere(store, repo.main)).toBe(NO_WRITER_WALK);

    // This release's walkless write (`endRecord`, `unprovenWalks`, a refinement whose walk was dropped).
    stored(store, "A", 3, "k0", missing.paths, before.imports(N));
    expect(trustHere(store, repo.main)).toBeNull();
    stored(store, "B", 4, "k1", resolved.paths);
    expect(trustHere(store, repo.main)).toBe(NO_WRITER_WALK);
  });

  it("B2: two walks at one key; the key's first walk does not prove the second writer's list", async () => {
    const repo = createRepo();
    const declared = [`${P}/test/x.mjs`, `${P}/test/y.mjs`] as RelativePath[];
    write(repo.main, {
      [`${P}/test/package.json`]: '{ "type": "module" }\n',
      [N]: 'await import("./link.mjs");\n',
      [declared[0] as string]: "export const x = 1;\n",
      [declared[1] as string]: "export const x = 2;\n",
    });
    const link = join(repo.main, `${P}/test/link.mjs`);
    symlinkSync("x.mjs", link);
    const graph = () =>
      createNodeTestGraph({ root: repo.main, cwd: join(repo.main, P), argv: [], testFiles: [N] });
    const toX = await graph();
    const first = assembleClosure({ testFile: REF, paths: toX.closure(N).paths }, declared);
    const walkX = toX.imports(N);
    rmSync(link);
    symlinkSync("y.mjs", link);
    const toY = await graph();
    const second = assembleClosure({ testFile: REF, paths: toY.closure(N).paths }, declared);
    const walkY = toY.imports(N);
    expect(second.paths).toEqual(first.paths);
    expect(walkY).not.toEqual(walkX);
    const hashOf = (path: string) => {
      try {
        return createHash("sha256")
          .update(readFileSync(join(repo.main, path)))
          .digest("hex");
      } catch {
        return null;
      }
    };
    const key = checkKey("env" as never, first, hashOf as never);
    expect(checkKey("env" as never, second, hashOf as never)).toBe(key);

    const store = openRepoStore(repo.commonDir);
    stored(store, "A", 1, key, first.paths, walkX);
    stored(store, "B", 2, key, second.paths, walkY);
    expect(connectionOf(store).all("SELECT key FROM test_file_imports").length).toBe(1);
    rmSync(join(repo.main, declared[1] as string));
    expect(trustHere(store, repo.main)).toBe(NO_WRITER_WALK);
  });
});
