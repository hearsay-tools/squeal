import { describe, expect, it } from "vitest";
import { readCommitReports } from "../../src/core/commit/store.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { CATCHUP_QUIET_MS } from "../../src/core/scheduler/quiet.js";
import { git } from "../hash/git-repo.js";
import type { CatchUpSide } from "./catch-up-fixture.js";
import {
  A,
  allCurrent,
  catchUpEnd,
  catchUpRuns,
  FILES,
  holdRunnerPart,
} from "./catch-up-quiet-fixture.js";
import { started } from "./edit-cut-fixture.js";
import { settle } from "./tier-yields-fixture.js";

/*
 * Row 011-495 (spec 011 C4 step 5 as amended 2026-12-07): a pass that
 * reports a move of `HEAD` to a commit with no stored report
 * (`reportHeadMove`, spec 019 D5) ends every lane's wait before catch-up,
 * and the pump that follows the pass starts the catch-up at once. A pass
 * on the same `HEAD`, a move back to a commit reported before and a watch
 * batch, which reports nothing (a rebase's steps), end none. Through the
 * scheduler on a virtual clock that moves only on `advance`. That the waits
 * after a cancel stay is `BacklogQuiet.endCatchUp`'s (`quiet-wake.test.ts`).
 *
 * Review 0.1.772 B1: the commit releases every revision through the one it
 * was seen at. A runner part of such a revision that applies after the
 * report, made by the same pass or in flight then, starts no wait again;
 * an edit after the commit starts one as any edit does.
 */

const head = (side: CatchUpSide) => git(side.root, ["rev-parse", "HEAD"]).trim();
const commit = (side: CatchUpSide, message: string) => {
  git(side.root, ["commit", "-qam", message]);
  return head(side);
};
const reported = (side: CatchUpSide, sha: string) =>
  (readCommitReports(side.store.meta, side.worktreeId)?.reports ?? []).some(
    (r) => r.commit === sha,
  );

/** The idle reconciliation pass (spec 001 D2): not a watch batch, so it reports a move. */
async function pass(side: CatchUpSide): Promise<void> {
  await side.scheduler.handleBatch({ trigger: "interval", paths: [] });
  await settle(side);
}

/** An edit of `src/a.ts`: its catch-up waits, none of it ran. */
async function edited(side: CatchUpSide): Promise<number> {
  const before = side.runner.runs.length;
  await side.edit("watch", A);
  await settle(side);
  expect(catchUpEnd(side)).toBe(side.now() + CATCHUP_QUIET_MS);
  expect(catchUpRuns(side, before)).toEqual([]);
  return before;
}

describe("a new commit ends the wait before catch-up (row 011-495)", { timeout: 120_000 }, () => {
  it("a watch batch after the commit ends nothing; the next pass ends it and catch-up runs at once", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    const before = await edited(side);
    side.advance(10_000);
    const sha = commit(side, "c1");

    await side.scheduler.handleBatch({ trigger: "watch", paths: [] });
    await settle(side);
    expect(reported(side, sha)).toBe(false);
    expect(catchUpEnd(side)).toBeDefined();
    expect(catchUpRuns(side, before)).toEqual([]);

    const at = side.now();
    await pass(side);
    expect(reported(side, sha)).toBe(true);
    // Red before row 011-495: the catch-up waited out the 110 s left.
    expect(catchUpEnd(side)).toBeUndefined();
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
    expect(side.now() - at).toBeLessThan(CATCHUP_QUIET_MS - 10_000);
  });

  it("a pass on the same HEAD, or a move back to a reported commit, ends nothing", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    await edited(side);
    const first = commit(side, "c1");
    await pass(side);
    expect(catchUpEnd(side)).toBeUndefined();
    expect(allCurrent(side)).toBe(true);

    // The same HEAD: the pass ends nothing.
    let before = await edited(side);
    const end = catchUpEnd(side);
    await pass(side);
    expect(catchUpEnd(side)).toBe(end);
    expect(catchUpRuns(side, before)).toEqual([]);

    // A second commit, new: ended.
    commit(side, "c2");
    await pass(side);
    expect(catchUpEnd(side)).toBeUndefined();
    expect(allCurrent(side)).toBe(true);

    // Back to the first, reported before: the wait stays.
    before = await edited(side);
    const again = catchUpEnd(side);
    git(side.root, ["reset", "-q", "--soft", first]);
    expect(reported(side, first)).toBe(true);
    await pass(side);
    expect(head(side)).toBe(first);
    expect(catchUpEnd(side)).toBe(again);
    expect(catchUpRuns(side, before)).toEqual([]);

    side.advance((again ?? 0) - side.now());
    await settle(side);
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
  });

  it("an edit committed before its reconciliation: the pass's own runner part starts no wait again", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    const before = await edited(side);
    side.advance(10_000);
    side.touch(A);
    const sha = commit(side, "c1");

    const at = side.now();
    await side.scheduler.handleBatch({
      trigger: "interval",
      paths: await statCandidates([A], createFsHasher(side.root, "sha1")),
    });
    await settle(side);
    expect(reported(side, sha)).toBe(true);
    // Red before review 0.1.772 B1's repair: the runner part waited 120 s from here.
    expect(catchUpEnd(side)).toBeUndefined();
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
    expect(side.now() - at).toBeLessThan(CATCHUP_QUIET_MS - 10_000);

    // An edit after the commit waits again, its full 120 s.
    const after = await edited(side);
    side.advance(CATCHUP_QUIET_MS - 1_000);
    await settle(side);
    expect(catchUpRuns(side, after)).toEqual([]);
    side.advance(1_000);
    await settle(side);
    expect(catchUpRuns(side, after).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
  });

  it("a runner part in flight when the commit is reported starts no wait again", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    const before = await edited(side);
    side.advance(10_000);
    const held = holdRunnerPart(side);
    await side.edit("watch", A);
    await held.entered;
    const sha = commit(side, "c1");

    const at = side.now();
    await side.scheduler.handleBatch({ trigger: "interval", paths: [] });
    expect(reported(side, sha)).toBe(true);
    expect(catchUpEnd(side)).toBeUndefined();

    held.release();
    await settle(side);
    // Red before review 0.1.772 B1's repair: the held part's cut started the wait again.
    expect(catchUpEnd(side)).toBeUndefined();
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
    expect(side.now() - at).toBeLessThan(CATCHUP_QUIET_MS - 10_000);

    // An edit after the commit waits again.
    const after = await edited(side);
    expect(catchUpRuns(side, after)).toEqual([]);
  });
});
