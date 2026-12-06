import { existsSync, mkdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { fileClassOf } from "../../src/core/state/file-class.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { Policy } from "../../src/core/types/policy.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, openRepoStore } from "./repo.js";
import { A, B, DATA, fixture, scoped, text } from "./runtime-files-fixture.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 026-111 (spec 026 D28.3 as amended 2026-12-06): a runtime file the
 * test run itself creates, declared `createdByRun`. Missing when its
 * readers are selected, it keys them as present, so the run that creates
 * it stores at the steady-state key in one pass, where row 026-110 runs
 * them twice. A run that ends with it still missing, or not a regular
 * file, stores nothing and leaves its readers `unknown`, naming it, with
 * no re-run. Runs record no observed reads, as the browser runs of the
 * incident (`research/browser-group-zero-results.md`).
 */

const BROWSER: CheckGroup = { name: "browser", runner: "vitest", at: "manual" };
const declared: Policy = {
  ...scoped,
  runtimeFiles: scoped.runtimeFiles.map((rule) => ({ ...rule, createdByRun: true })),
};
const UNMADE = `runtime files declared createdByRun were missing or not regular files when the run ended (${DATA})`;

function classOf(h: Harness, path: string) {
  const id = h.worktreeId as WorktreeId;
  const row = h.store.testFileKeys.list(id).find((r) => r.testFile.path === path);
  const own = h.store.knownStates
    .list(id)
    .filter((s) => s.check.kind !== "setup" && s.check.testPath === path);
  return fileClassOf(row, own);
}

function passes(h: Harness, path: string) {
  const results = h.store.results.byKey(h.keyOf(path));
  expect(results.length, path).toBeGreaterThan(0);
  expect(
    results.every((r) => r.outcome === "pass"),
    path,
  ).toBe(true);
  expect(classOf(h, path), path).toBe("current");
}

function unknownWith(h: Harness, path: string, reason: string) {
  const entry = readUnknownFiles(h.store, h.worktreeId as WorktreeId).get(
    testFileId({ project: "", path }),
  );
  expect(entry, path).toMatchObject({ ran: true, samples: [DATA], reason });
  expect(classOf(h, path), path).toBe("unknown");
  expect(h.store.results.byKey(h.keyOf(path)), path).toEqual([]);
}

/** A fresh worktree of the fixture: its readers never ran, the runtime file is not there. */
async function fresh({ policy = declared, manual = false } = {}) {
  const repo = fixture(false);
  rmSync(join(repo.main, DATA));
  const store = openRepoStore(repo.commonDir);
  const h = await openHarness(repo.main, store, repo.commonDir, {
    policy: manual ? { ...policy, checks: [BROWSER] } : policy,
  });
  return { h, repo, store };
}

/** Each run writes the runtime file when it is missing, as the test's own environment start-up does. */
function creates(h: Harness) {
  h.runner.beforeRun = () => {
    if (!existsSync(join(h.root, DATA))) h.write(DATA, text(1234));
  };
}

describe("a runtime file the run creates, declared createdByRun (row 026-111)", SLOW, () => {
  it("stores the first run's pass at the key a worktree with the file has", async () => {
    const { h, repo, store } = await fresh();
    creates(h);
    const keys = { A: null as string | null, B: null as string | null };
    await h.scheduler.start();
    keys.A = h.keyOf(A);
    keys.B = h.keyOf(B);
    await h.quiet();
    for (const path of [A, B]) {
      expect(h.runsOf(path), path).toHaveLength(1);
      passes(h, path);
    }
    expect([h.keyOf(A), h.keyOf(B)], "the key it ran at").toEqual([keys.A, keys.B]);
    // A worktree with the file there, undeclared, keys alike and adopts the pass.
    const other = addWorktree(repo.main, repo.dir, "created-other");
    mkdirSync(join(other, ".runtime"));
    const steady = await openHarness(other, store, repo.commonDir, { policy: scoped });
    steady.write(DATA, text(4321));
    await steady.scheduler.start();
    await steady.quiet();
    expect(steady.keyOf(A)).toBe(h.keyOf(A));
    expect(steady.runsOf(A), "adopted, not run").toHaveLength(0);
    passes(steady, A);
  });

  it("resolves a narrow request of a manual group on its first run", async () => {
    const { h } = await fresh({ manual: true });
    creates(h);
    await h.scheduler.start();
    await h.quiet();
    expect(h.runsOf(A), "a manual group runs on request only").toHaveLength(0);
    const request = await h.scheduler.requestGroupPaths?.("browser", [A]);
    expect(request?.narrow).toBeDefined();
    await h.quiet();
    expect(h.runsOf(A)).toHaveLength(1);
    passes(h, A);
  });

  it.each([
    ["missing", () => {}],
    ["a directory", (h: Harness) => mkdirSync(join(h.root, DATA))],
    [
      "a symlink",
      (h: Harness) => {
        h.write("elsewhere.json", text(1234));
        symlinkSync(join(h.root, "elsewhere.json"), join(h.root, DATA));
      },
    ],
  ])(
    "stores nothing and leaves the readers unknown when the file is %s at the run's end, with no re-run",
    async (_, end) => {
      const { h } = await fresh();
      let runs = 0;
      h.runner.beforeRun = () => {
        runs += 1;
        if (runs === 1) end(h);
      };
      await h.scheduler.start();
      await h.quiet();
      for (const path of [A, B]) {
        expect(h.runsOf(path), path).toHaveLength(1);
        unknownWith(h, path, UNMADE);
      }
    },
  );

  it.each([
    ["rewritten during the run, stores its pass", true],
    ["deleted during the run and not recreated, leaves its readers unknown", false],
  ])("a file present at the pick, %s", async (_, recreate) => {
    const { h } = await fresh();
    h.write(DATA, text(1111));
    let runs = 0;
    h.runner.beforeRun = () => {
      runs += 1;
      if (runs > 1) return;
      h.remove(DATA);
      if (recreate) h.write(DATA, text(2222));
    };
    await h.scheduler.start();
    await h.quiet();
    for (const path of [A, B]) {
      expect(h.runsOf(path), path).toHaveLength(1);
      if (recreate) passes(h, path);
      else unknownWith(h, path, UNMADE);
    }
  });

  it.each([
    ["on", scoped, declared],
    ["off", declared, scoped],
  ])(
    "stores nothing from a run during which a policy reload turned createdByRun %s",
    async (_, before, after) => {
      const repo = fixture(false);
      const store = openRepoStore(repo.commonDir);
      const h = await openHarness(repo.main, store, repo.commonDir, {
        policy: before,
        reloadPolicy: (changes) =>
          changes.some((c) => c.path === "squeal.config.json") ? after : null,
      });
      let release = () => {};
      const gate = new Promise<void>((resolve) => {
        release = resolve;
      });
      onTestFinished(() => release());
      let began = false;
      h.runner.beforeRun = async () => {
        if (began) return;
        began = true;
        await gate;
      };
      await h.scheduler.start();
      await expect.poll(() => began, { timeout: 5000 }).toBe(true);
      const first = h.runner.runs[0]?.options.runId;
      try {
        h.write("squeal.config.json", "{}\n");
        await h.batch("squeal.config.json");
      } finally {
        release();
      }
      await h.quiet();
      for (const path of [A, B]) {
        const current = store.results.byKey(h.keyOf(path));
        expect(current.length, path).toBeGreaterThan(0);
        expect(
          current.every((r) => r.provenance.runId !== first),
          "no result of the run the reload crossed",
        ).toBe(true);
      }
    },
  );
});
