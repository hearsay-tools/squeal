import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import { fileClassOf } from "../../src/core/state/file-class.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { Policy } from "../../src/core/types/policy.js";
import { SLOW } from "./cleanup.js";
import { openRepoStore } from "./repo.js";
import { A, B, DATA, fixture, scoped, text } from "./runtime-files-fixture.js";
import { type Harness, openHarness } from "./vitest-harness.js";

/*
 * Row 026-110 (`research/browser-group-zero-results.md`, fix F1): a runtime
 * file missing when a reader is selected keys it apart (row 026-106). The
 * test's own environment start-up creates the file during the run, so the
 * runtime identity at record differs from the selected one, and the record
 * stores nothing. Before, the file then had no result, no queue entry and no
 * state, and `squeal run <group> <path> --wait` ended "without a current
 * result" (exit 3). Now it is re-queued at the key with the file present,
 * counted as a discard: the next run stores, and three runs in a row that
 * each move the identity leave it `unknown`, naming the runtime files.
 *
 * The incident's runs were Vitest browser runs, which record no observed
 * reads: with `observe`, a run's observed growth re-keys and queues the
 * file through `addObserved` and hides the dead end, so the cases run
 * without it, and the first also with it. Each case first runs the readers
 * with the file present, then edits them, so no stored pass stands at
 * their key with the file present, as in a fresh worktree of a new
 * revision.
 */

const BROWSER: CheckGroup = { name: "browser", runner: "vitest", at: "manual" };

/** The wait's class of `path` (`fileClassOf`, as a named or group wait reads the store). */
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

/** Holds every run after the next one until `release`; `held` turns true once one waits. */
function holdAfterNext(h: Harness) {
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  onTestFinished(() => release());
  const state = { runs: 0, held: false, release: () => release() };
  h.gate.before = async () => {
    state.runs += 1;
    if (state.runs === 1) return;
    state.held = true;
    await gate;
  };
  return state;
}

/**
 * A harness whose readers ran once with the file present, then were edited
 * with the file removed, both watch events handled: each reader is keyed
 * apart, missing the file (row 026-106), and no pass stands at its key with
 * the file present. From then on every run writes the file when it is
 * missing, as the test's own environment start-up does.
 */
async function primed({ manual = false, observe = false } = {}) {
  const repo = fixture(false);
  const store = openRepoStore(repo.commonDir);
  const policy: Policy = manual ? { ...scoped, checks: [BROWSER] } : scoped;
  const h = await openHarness(repo.main, store, repo.commonDir, { observe, policy });
  await h.scheduler.start();
  if (manual) await h.scheduler.requestGroup(BROWSER.name);
  await h.quiet();
  for (const path of [A, B]) {
    expect(h.runsOf(path), path).toHaveLength(1);
    passes(h, path);
  }
  h.remove(DATA);
  for (const path of [A, B])
    h.write(path, `${readFileSync(join(h.root, path), "utf8")}// edited\n`);
  await h.batch(DATA, A, B);
  /** The key each reader's runs ran at, in order. */
  const ranAt = new Map<string, (string | null)[]>();
  h.runner.beforeRun = (files) => {
    for (const { path } of files) ranAt.set(path, [...(ranAt.get(path) ?? []), h.keyOf(path)]);
    if (!existsSync(join(h.root, DATA))) h.write(DATA, text(1234));
  };
  return { h, ranAt };
}

describe("a runtime file that appears during a run (row 026-110)", SLOW, () => {
  it.each([false, true])(
    "re-queues the reader at the key with the file present, and the next run stores its pass (observe=%s)",
    async (observe) => {
      const { h, ranAt } = await primed({ observe });
      const hold = holdAfterNext(h);
      await expect.poll(() => h.runsOf(A).length, { timeout: 20_000 }).toBe(2);
      // The run's record committed: A is queued again, never "no states and nothing queued".
      await expect.poll(() => hold.held, { timeout: 20_000 }).toBe(true);
      for (const path of [A, B]) {
        expect(classOf(h, path), path).toBe("pending");
        expect(h.keyOf(path), "not at the key it ran at, missing the file").not.toBe(
          ranAt.get(path)?.[0],
        );
      }
      hold.release();
      await h.quiet();
      for (const path of [A, B]) {
        expect(h.runsOf(path), path).toHaveLength(3);
        passes(h, path);
        // The re-run ran, and stored, at the key with the file present.
        expect(ranAt.get(path)?.[1], path).toBe(h.keyOf(path));
      }
      // The watch event for the created file moves nothing more.
      const runs = h.runsOf(A).length;
      await h.batch(DATA);
      await h.quiet();
      expect(h.runsOf(A)).toHaveLength(runs);
      passes(h, A);
    },
  );

  it("holds a narrow request of a manual group for the re-run, which resolves to its pass", async () => {
    const { h } = await primed({ manual: true });
    await h.quiet();
    expect(h.runsOf(A), "a manual group runs on request only").toHaveLength(1);
    const hold = holdAfterNext(h);
    const request = await h.scheduler.requestGroupPaths?.("browser", [A]);
    expect(request?.narrow).toBeDefined();
    await expect.poll(() => h.runsOf(A).length, { timeout: 20_000 }).toBe(2);
    await expect.poll(() => hold.held, { timeout: 20_000 }).toBe(true);
    // What `squeal run browser test/a.test.ts --wait` reads after that run: pending, not "no result".
    expect(classOf(h, A)).toBe("pending");
    hold.release();
    await h.quiet();
    expect(h.runsOf(A)).toHaveLength(3);
    passes(h, A);
  });

  it("leaves the reader unknown, naming the runtime file, after three runs in a row move its identity", async () => {
    const { h } = await primed();
    // Each run flips the descriptor: created when missing, removed when present.
    h.runner.beforeRun = () => {
      if (existsSync(join(h.root, DATA))) h.remove(DATA);
      else h.write(DATA, text(1234));
    };
    await h.quiet();
    expect(h.runsOf(A)).toHaveLength(4);
    // It never stored a result at these keys, so the file itself is what is unknown, with why.
    const entry = readUnknownFiles(h.store, h.worktreeId as WorktreeId).get(
      testFileId({ project: "", path: A }),
    );
    expect(entry).toMatchObject({ ran: true, samples: [DATA] });
    expect(entry?.reason).toBe(
      `3 runs in a row saw runtime files appear or go during the run (${DATA})`,
    );
    expect(classOf(h, A)).toBe("unknown");
  });
});
