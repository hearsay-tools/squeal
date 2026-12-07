import { existsSync, rmSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { fileClassOf } from "../../src/core/state/file-class.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Policy } from "../../src/core/types/policy.js";
import type { FileRuntimeUnmade, RunOptions, RunReport } from "../../src/core/types/runner.js";
import { SLOW } from "./cleanup.js";
import { openRepoStore } from "./repo.js";
import { A, B, DATA, fixture, scoped, text } from "./runtime-files-fixture.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 026-113 (spec 026 D28.3 as amended 2026-12-07): a completed file that
 * ran on a remote machine has its `createdByRun` runtime files checked
 * there, as its report's `remoteRuntimeUnmade` carries, not on this
 * worktree's disk; a file the report names no remote check for (it ran
 * here) keeps the local check. The runs are real Vitest runs here: each
 * makes the runtime file before it starts, so the readers pass, and the
 * report is given the remote check a lane would carry.
 */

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

function unknownWith(h: Harness, path: string) {
  const entry = readUnknownFiles(h.store, h.worktreeId as WorktreeId).get(
    testFileId({ project: "", path }),
  );
  expect(entry, path).toMatchObject({ ran: true, samples: [DATA], reason: UNMADE });
  expect(classOf(h, path), path).toBe("unknown");
  expect(h.store.results.byKey(h.keyOf(path)), path).toEqual([]);
}

/** A fresh worktree of the fixture under `policy`: its readers never ran, the runtime file is not here. */
async function fresh(policy: Partial<Policy> = declared, reloadPolicy?: (p: Policy) => Policy) {
  const repo = fixture(false);
  rmSync(join(repo.main, DATA));
  const store = openRepoStore(repo.commonDir);
  const h = await openHarness(repo.main, store, repo.commonDir, {
    policy,
    ...(reloadPolicy === undefined
      ? {}
      : {
          reloadPolicy: (changes) =>
            changes.some((c) => c.path === "squeal.config.json")
              ? reloadPolicy(policy as Policy)
              : null,
        }),
  });
  return { h, store };
}

/**
 * Each run as a remote one: `remote(file)` is the check the lane carries
 * for `file` (`undefined`: it ran here, and carries none). `after` runs on
 * this disk once the run ended, before the report reaches the scheduler.
 */
function remotely(
  h: Harness,
  remote: (file: TestFileRef) => readonly string[] | undefined,
  after: () => void = () => {},
) {
  const run = h.runner.run.bind(h.runner);
  Object.assign(h.runner, {
    run: async (files: readonly TestFileRef[], options: RunOptions): Promise<RunReport> => {
      const report = await run(files, options);
      after();
      const checks: FileRuntimeUnmade[] = report.completedFiles.flatMap((testFile) => {
        const paths = remote(testFile);
        return paths === undefined ? [] : [{ testFile, paths }];
      });
      return checks.length === 0 ? report : { ...report, remoteRuntimeUnmade: checks };
    },
  });
}

/** The readers' own environment start-up: the runtime file here before each run. */
function makesHere(h: Harness) {
  h.runner.beforeRun = () => {
    if (!existsSync(join(h.root, DATA))) h.write(DATA, text(1234));
  };
}

describe("createdByRun runtime files checked where the run ran (row 026-113)", SLOW, () => {
  it("stores the first run's pass when the remote made the file, though it is gone here", async () => {
    const { h } = await fresh();
    makesHere(h);
    remotely(
      h,
      () => [],
      () => h.remove(DATA),
    );
    await h.scheduler.start();
    const keys = [h.keyOf(A), h.keyOf(B)];
    await h.quiet();
    expect(existsSync(join(h.root, DATA)), "gone here").toBe(false);
    for (const path of [A, B]) {
      expect(h.runsOf(path), path).toHaveLength(1);
      passes(h, path);
    }
    expect([h.keyOf(A), h.keyOf(B)], "the key it ran at").toEqual(keys);
  });

  it("stores nothing and leaves the readers unknown when the remote left it unmade, though it is here", async () => {
    const { h } = await fresh();
    makesHere(h);
    remotely(h, () => [DATA]);
    await h.scheduler.start();
    await h.quiet();
    expect(existsSync(join(h.root, DATA)), "a regular file here").toBe(true);
    for (const path of [A, B]) {
      expect(h.runsOf(path), path).toHaveLength(1);
      unknownWith(h, path);
    }
  });

  it("checks a remote file there and a file run here on this disk, in one run", async () => {
    const { h } = await fresh();
    makesHere(h);
    remotely(
      h,
      (file) => (file.path === A ? [] : undefined),
      () => h.remove(DATA),
    );
    await h.scheduler.start();
    await h.quiet();
    expect(
      h.runner.runs.some((r) => r.files.length === 2),
      "one tier of both",
    ).toBe(true);
    expect(h.runsOf(A)).toHaveLength(1);
    passes(h, A);
    expect(h.runsOf(B)).toHaveLength(1);
    unknownWith(h, B);
  });

  it.each([
    ["on", scoped, declared, () => [] as string[]],
    ["off", declared, scoped, () => [] as string[]],
    // Review 0.1.782 B1: a stale remote unmade list (including fail-closed) must not suppress rerun when createdByRun turns off.
    ["off with remote unmade", declared, scoped, () => [DATA]],
  ])(
    "stores nothing from a remote run during which a policy reload turned createdByRun %s",
    async (_, before, after, unmadeOnRemote) => {
      const { h, store } = await fresh(before, () => after);
      makesHere(h);
      remotely(h, unmadeOnRemote);
      let release = () => {};
      const gate = new Promise<void>((resolve) => {
        release = resolve;
      });
      onTestFinished(() => release());
      let began = false;
      let first: string | null = null;
      h.gate.before = (_files, options) => {
        first ??= options.runId;
      };
      const make = h.runner.beforeRun;
      h.runner.beforeRun = async (files) => {
        await make?.(files);
        if (began) return;
        began = true;
        await gate;
      };
      await h.scheduler.start();
      await expect.poll(() => began, { timeout: 5000 }).toBe(true);
      try {
        h.write("squeal.config.json", "{}\n");
        await h.batch("squeal.config.json");
      } finally {
        release();
      }
      await h.quiet();
      const crossed = h.runner.runs.find((r) => r.options.runId === first);
      expect(crossed?.report.completedFiles, "the run the reload crossed").toHaveLength(2);
      for (const path of [A, B]) {
        const current = store.results.byKey(h.keyOf(path));
        expect(current.length, path).toBeGreaterThan(0);
        expect(
          current.every((r) => r.provenance.runId !== crossed?.options.runId),
          "no result of the run the reload crossed",
        ).toBe(true);
      }
    },
  );
});
