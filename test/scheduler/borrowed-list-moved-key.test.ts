import { spawnSync } from "node:child_process";
import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { listWalkKeys } from "../../src/core/store/list-walks.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 011-489 (review 011-487-0.1.756 S1): the writer's current key can move
 * back to an older key whose walk did not write the shared list. Two git
 * worktrees on one store, the real scheduler, Vitest adapter and keying, as
 * `borrowed-list.test.ts`.
 *
 * A (main) runs `T` while `src/x` has no file: key K0, an unresolved walk at
 * K0. B adds `src/x.js` and walks `T` last: the shared list names it. B then
 * deletes `src/x.js`; the batch re-keys `T` over that list and commits before
 * the runner refines it, so B's key is K0 again while the list still names
 * `src/x.js`. B's refinement is held there. Main gains a `src/x.ts` that fails
 * `T`, and A starts lookup-only: the walk at B's key is A's unresolved one, not
 * the one that wrote B's list.
 *
 * relative: K0's walk names the unresolved `../src/x` as `src/x`, absent here,
 * so the rule refused already. alias: an `@x/x` that resolves nowhere is a
 * bare specifier to the walk, so K0's walk names no path at all; before the
 * row the rule took it as the writer of B's list and A held K0's pass.
 */

const T = "test/t.test.ts";
const REF: TestFileRef = { project: "", path: T };
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };
/** T reads ../src/x when it exists, a default otherwise: a pass with or without the file. */
const RELATIVE =
  'import { expect, it } from "vitest";\n\nconst mod = await import("../src/x").catch(() => ({ x: 1 }));\n\nit("x", () => expect(mod.x).toBe(1));\n';
const ALIASED = RELATIVE.replace('"../src/x"', '"@x/x"');
const CONFIG =
  'import { fileURLToPath } from "node:url";\nimport { defineConfig } from "vitest/config";\n\n' +
  'export default defineConfig({\n  resolve: { alias: { "@x": fileURLToPath(new URL("./src", import.meta.url)) } },\n' +
  '  test: { include: ["test/**/*.test.ts"], testTimeout: 60_000 },\n});\n';

type Started = Awaited<ReturnType<typeof started>>;

/** A start of `root` under `policy`, its closure walks recorded. */
async function started(root: string, commonDir: string, policy: Partial<Policy>) {
  const store = openRepoStore(commonDir);
  // Registered as a daemon registers it: pruning keeps the walks at the keys its rows hold.
  store.worktrees.upsert({
    id: worktreeIdFor(root),
    root,
    commonDir,
    isMain: root === realpathSync(join(commonDir, "..")),
    registeredAt: Date.now(),
    daemon: null,
  });
  const h: Harness = await openHarness(root, store, commonDir, { policy });
  const walked: string[] = [];
  const closure = h.runner.closure.bind(h.runner);
  h.runner.closure = async (testFile) => {
    walked.push(testFile.path);
    return closure(testFile);
  };
  await h.scheduler.start();
  await h.quiet();
  return { h, walked };
}

/** B: a branch worktree that adds `src/x.js` after its start, so its walk of `T` resolves it. */
async function branchResolves(repo: ReturnType<typeof createRepo>): Promise<Started> {
  const b = await started(addWorktree(repo.main, repo.dir, "b"), repo.commonDir, RUN_MISSING);
  b.h.write("src/x.js", "export const x = 1;\n");
  await b.h.batch("src/x.js");
  await b.h.quiet();
  return b;
}

/** The window: B deletes `src/x.js`, its refinement held after the batch committed its keys. */
function heldAfterDelete(b: Started): { close(): Promise<void> } {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  const invalidate = b.h.runner.invalidate.bind(b.h.runner);
  b.h.runner.invalidate = async (paths) => {
    await held;
    return invalidate(paths);
  };
  b.h.remove("src/x.js");
  const batch = b.h.batch("src/x.js");
  return {
    async close() {
      release();
      await batch;
      await b.h.quiet();
      await b.h.scheduler.close();
    },
  };
}

/** A's lookup-only start inside B's window, with main's `src/x.ts` failing `T`. */
async function startInWindow(files: Record<string, string>) {
  const repo = createRepo();
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo.main, path)), { recursive: true });
    writeFileSync(join(repo.main, path), text);
  }
  git(repo.main, ["add", "-A"]);
  git(repo.main, ["commit", "-qm", "main: T"]);

  const a0 = await started(repo.main, repo.commonDir, RUN_MISSING);
  const k0 = a0.h.keyOf(T);
  await a0.h.scheduler.close();

  const b = await branchResolves(repo);
  const shared = () => b.h.store.testFiles.get(REF);
  expect(shared()?.closure.paths).toContain("src/x.js");
  expect(b.h.keyOf(T)).not.toBe(k0);
  const recorded = () => listWalkKeys(b.h.store)(REF, shared()?.closure.paths ?? []);
  expect(recorded()?.key, "B's scheduler records its list's walk at its key").toBe(b.h.keyOf(T));
  const held = heldAfterDelete(b);
  try {
    await expect.poll(() => b.h.keyOf(T), { timeout: 30_000 }).toBe(k0);
    expect(shared()?.closure.paths, "the list B's walk wrote").toContain("src/x.js");
    expect(shared()?.updatedBy).toBe(b.h.worktreeId);
    expect(recorded()?.key, "the list's walk is still the one at B's earlier key").not.toBe(k0);

    writeFileSync(join(repo.main, "src/x.ts"), "export const x = 2;\n");
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: src/x.ts fails T"]);
    const a = await started(repo.main, repo.commonDir, LOOKUP_ONLY);
    const state = a.h.store.knownStates
      .list(a.h.worktreeId)
      .find((row) => row.check.kind === "test" && row.check.testPath === T);
    return {
      k0,
      walked: a.walked.filter((path) => path === T).length,
      key: a.h.keyOf(T),
      outcome: state?.outcome ?? null,
      validity: state?.validity ?? null,
      vitest: vitestHere(repo.main),
    };
  } finally {
    await held.close();
  }
}

describe("a writer whose key moved back to an older walk (row 011-489)", SLOW, () => {
  it("relative: K0's walk names the unresolved src/x, absent here; A walks T", async () => {
    const start = await startInWindow({ [T]: RELATIVE });
    expect(start.walked, "B's list names src/x.js, absent here, and is not proven").toBe(1);
    expect(start.key).not.toBe(start.k0);
    expect(start.validity).not.toBe("current");
  });

  it("alias: K0's walk names no path and did not write B's list; A walks T, no false pass", async () => {
    const start = await startInWindow({ [T]: ALIASED, "vitest.config.ts": CONFIG });
    expect(start.vitest, "Vitest on A's tree: src/x.ts fails T").toBe("fail");
    const held = `${start.key === start.k0 ? "K0" : "own key"}, ${start.outcome}, ${start.validity}`;
    expect(start.walked, `no walk of B's list is stored: walked (held: ${held})`).toBe(1);
    expect(start.key).not.toBe(start.k0);
    expect(
      start.outcome === "pass" && start.validity === "current",
      `K0's pass is not taken (${start.outcome}, ${start.validity})`,
    ).toBe(false);
  });
});

/** Vitest itself on `root`'s tree, `vitest run test/t.test.ts`, bounded: its verdict. */
function vitestHere(root: string): "pass" | "fail" {
  const bin = join(import.meta.dirname, "../../node_modules/.bin/vitest");
  const out = spawnSync(bin, ["run", T, "--maxWorkers=1"], {
    cwd: root,
    encoding: "utf8",
    timeout: 60_000,
    env: { ...process.env, CI: "1" },
  });
  return out.status === 0 ? "pass" : "fail";
}
