import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import type { Policy } from "../../src/core/types/policy.js";
import { refusals, refuseTransactions, through } from "./busy-keying-fixture.js";
import { A, B, dormantSide, keyedBefore, keyOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 011-498 (gh-371 slice 2, finding 3): the wake cleared the owed
 * baseline and the owed edits before it ran the baseline, so one that threw
 * left the worktree unkeyed until a restart. Both stay owed until it ends:
 * the next wake runs it, with the edits the failed one was given; the wake
 * runs under the scheduler's lock, so no two overlap, and a closed
 * scheduler runs none.
 */

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

const ENVIRONMENTS = through("setEnvironments", "scheduler/keying.ts");

/** A dormant worktree beside a keyed one; its runner's environment reads counted, overlaps too. */
async function dormant() {
  const before = await keyedBefore();
  const made = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    policy: LOOKUP_ONLY,
    busy: true,
  });
  const reads = { total: 0, open: 0, most: 0 };
  const environment = made.runner.environment;
  made.runner.environment = async () => {
    reads.total += 1;
    reads.open += 1;
    reads.most = Math.max(reads.most, reads.open);
    try {
      return await environment();
    } finally {
      reads.open -= 1;
    }
  };
  return { ...made, reads };
}

describe("a woken baseline that fails (row 011-498)", { timeout: 90_000 }, () => {
  it("a non-busy error keeps it and the owed edit owed; the next edit's wake runs both", async () => {
    const { side, remote, runner, reads } = await dormant();
    const plan = refusals(1);
    const restore = refuseTransactions(
      side.store,
      plan,
      ENVIRONMENTS,
      () => new Error("disk I/O error"),
    );
    try {
      await side.edit("watch", "src/core.ts");
      await expect.poll(() => remote.wakes(), { timeout: 20_000 }).toBe(1);
      await side.rest();
    } finally {
      restore();
    }
    expect(plan.refused(), "the baseline failed").toBe(1);
    expect(keyOf(side, A), "the failed baseline keyed nothing").toBeNull();

    // B's source only: A runs only by the edit the failed baseline was given.
    await side.edit("watch", "src/other.ts");
    await side.rest();
    await expect.poll(() => keyOf(side, A), { timeout: 20_000 }).not.toBeNull();
    expect(keyOf(side, B)).not.toBeNull();
    await expect.poll(() => runner.runsOf(A).length, { timeout: 20_000 }).toBeGreaterThan(0);
    await expect.poll(() => side.current(A), { timeout: 20_000 }).toBe(true);
    expect(reads.most, "no two baselines at once").toBe(1);
  });

  it("an edit's refinement while it waits to retry runs after it, once the store frees", async () => {
    const { side, remote, runner, reads } = await dormant();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = refuseTransactions(side.store, plan, ENVIRONMENTS);
    try {
      await side.edit("watch", "src/core.ts");
      await expect.poll(() => remote.wakes(), { timeout: 20_000 }).toBe(1);
      await expect.poll(() => plan.refused(), { timeout: 20_000 }).toBeGreaterThan(1);
      // The baseline holds the lock between its tries: the batch waits for it.
      const second = side.edit("watch", "src/other.ts");
      await sleep(50);
      plan.free();
      await second;
      await side.rest();
    } finally {
      restore();
    }
    expect(keyOf(side, A)).not.toBeNull();
    expect(keyOf(side, B)).not.toBeNull();
    await expect.poll(() => runner.runsOf(A).length, { timeout: 20_000 }).toBeGreaterThan(0);
    await expect.poll(() => runner.runsOf(B).length, { timeout: 20_000 }).toBeGreaterThan(0);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
    expect(reads.total, "one baseline: one environment read").toBe(1);
  });

  it("a close during the retry's backoff ends it; nothing runs after the close", async () => {
    const { side, remote, reads } = await dormant();
    const plan = refusals(Number.POSITIVE_INFINITY);
    const restore = refuseTransactions(side.store, plan, ENVIRONMENTS);
    try {
      await side.edit("watch", "src/core.ts");
      await expect.poll(() => remote.wakes(), { timeout: 20_000 }).toBe(1);
      await expect.poll(() => plan.refused(), { timeout: 20_000 }).toBeGreaterThan(1);
      await side.scheduler.close();
      const refused = plan.refused();
      const read = reads.total;
      await sleep(600);
      expect(plan.refused(), "no try after the close").toBe(refused);
      expect(reads.total, "no baseline after the close").toBe(read);
    } finally {
      restore();
    }
    expect(keyOf(side, A)).toBeNull();
  });
});
