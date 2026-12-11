import { describe, expect, it } from "vitest";
import { readDaemonNotes } from "../../src/core/notes.js";
import {
  omittedTestFilesMetaKey,
  readOmittedTestFiles,
} from "../../src/core/scheduler/omitted-test-files.js";
import { busyWaits } from "./busy-fixture.js";
import { refuseMeta, refusals } from "./busy-keying-fixture.js";
import { type CatchUpSide, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { A, B, FILES, keyOf } from "./dormant-fixture.js";

/*
 * Row 011-498 (gh-371 slice 2, finding 2): the omitted count a listing
 * records was written inside the runner call's `tryRunner`, so a busy
 * store's refusal of it read as `runner testFiles failed: database is
 * locked`: the listing counted failed, every file lost its key and status
 * read "no key, a runner call failed" until the next edit. The write now
 * follows the call, in the step that retries a busy store's refusal.
 */

function side() {
  const repo = catchUpRepo(FILES, ["docs/foo.md"]);
  return catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    scheduler: { busyWaits: busyWaits(), busySliceMs: 10 },
  });
}

/** The notes that name a failed runner call. */
function runnerFailures(s: CatchUpSide): string[] {
  return readDaemonNotes(s.store, s.worktreeId)
    .map((note) => note.text)
    .filter((text) => /runner .* failed|database is locked/.test(text));
}

describe("a busy refusal of the listing's omitted count (row 011-498)", { timeout: 60_000 }, () => {
  it("in a baseline: no runner failure, files keyed, the count lands once the store frees", async () => {
    const s = side();
    const plan = refusals(3);
    const restore = refuseMeta(s.store, omittedTestFilesMetaKey(s.worktreeId), plan);
    try {
      await s.scheduler.start();
      await s.rest();
    } finally {
      restore();
    }
    expect(plan.refused(), "the write was refused").toBe(3);
    expect(runnerFailures(s)).toEqual([]);
    expect(keyOf(s, A), "A keyed").not.toBeNull();
    expect(keyOf(s, B), "B keyed").not.toBeNull();
    expect(readOmittedTestFiles(s.store, s.worktreeId)).toBe(0);
  });

  it("in a refinement's listing: no runner failure, keys kept, the count lands", async () => {
    const s = side();
    await s.scheduler.start();
    await s.rest();
    s.store.meta.delete(omittedTestFilesMetaKey(s.worktreeId));
    // Row 011-493: an `invalidate` that reports `relist` lists again.
    s.runner.invalidate = async () => ({ recreatedProjects: [], relist: true });
    const listed = s.runner.testFiles;
    let listings = 0;
    s.runner.testFiles = async () => {
      listings += 1;
      return listed();
    };
    const plan = refusals(3);
    const restore = refuseMeta(s.store, omittedTestFilesMetaKey(s.worktreeId), plan);
    try {
      await s.edit("watch", "src/core.ts");
      await s.rest();
    } finally {
      restore();
    }
    expect(plan.refused(), "the write was refused").toBe(3);
    expect(listings, "listed once: a refused write calls no runner again").toBe(1);
    expect(runnerFailures(s)).toEqual([]);
    expect(keyOf(s, A), "A keyed").not.toBeNull();
    expect(keyOf(s, B), "B keyed").not.toBeNull();
    await expect.poll(() => s.current(A), { timeout: 20_000 }).toBe(true);
    expect(readOmittedTestFiles(s.store, s.worktreeId)).toBe(0);
  });
});
