import { describe, expect, it } from "vitest";
import { addHeldFile } from "../../src/core/scheduler/held.js";
import type { Policy } from "../../src/core/types/policy.js";
import { refusals, refuseTransactions, through } from "./busy-keying-fixture.js";
import { A, B, calls, dormantSide, keyedBefore, keyOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 011-498 (gh-371 slice 2, finding 3): a woken baseline's writes before
 * its last commit were tried once; a busy store's refusal threw out of the
 * baseline, which had cleared what it owed, so the worktree stayed unkeyed
 * until a restart. Each write is now tried again until the store frees,
 * with no runner call made again.
 */

const LOOKUP_ONLY: Partial<Policy> = {
  ...groupPolicy({ checks: [UNIT] }),
  baseline: { onStart: "lookup-only" },
};

interface Seam {
  /** Whether a write's stack is the seam's (`through`). */
  readonly when: (stack: string | undefined) => boolean;
  /** Plant a file a heal left held, so the baseline's take writes. */
  readonly held?: boolean;
}

const BASELINE = through("baseline", "scheduler/bootstrap.ts");
const CLOSURES = through("storeClosures", "scheduler/revision.ts");
const GRAPH = through("recordImportGraph", "store/import-edges.ts");

/** A dormant worktree beside a keyed one, woken by a code edit, with `seam`'s writes refused 3 times. */
async function woken(seam: Seam, refuse: boolean) {
  const before = await keyedBefore();
  const dormant = await dormantSide({
    repo: before.repo,
    root: before.repo.other,
    policy: LOOKUP_ONLY,
    busy: true,
  });
  const { side, remote } = dormant;
  if (seam.held === true) {
    // At the wake, after the edit's pass took what was held then: the baseline's take writes.
    const wake = remote.dormancy.wake;
    remote.dormancy.wake = () => {
      side.store.transaction(() =>
        addHeldFile(side.store, side.worktreeId, { testFile: before.row.testFile, key: "k-held" }),
      );
      wake();
    };
  }
  const plan = refusals(refuse ? 3 : 0);
  const restore = refuseTransactions(side.store, plan, seam.when);
  try {
    await side.edit("watch", "src/core.ts");
    await expect.poll(() => remote.wakes(), { timeout: 20_000 }).toBe(1);
    await side.rest();
  } finally {
    restore();
  }
  return { ...dormant, plan };
}

describe("a woken baseline whose write a busy store refuses (row 011-498)", {
  timeout: 90_000,
}, () => {
  it.each<[string, Seam]>([
    [
      "the held files' take",
      {
        // The baseline's take, not the edit's pass's (`Ledger.confirmHeld`).
        when: (s) => through("takeHeldFiles", "scheduler/held.ts")(s) && BASELINE(s),
        held: true,
      },
    ],
    ["the environments", { when: through("setEnvironments", "scheduler/keying.ts") }],
    ["the environments' import graph", { when: (s) => GRAPH(s) && !CLOSURES(s) }],
    ["the closures", { when: CLOSURES }],
  ])("%s: completes once the store frees, files keyed, no extra runner call", async (_, seam) => {
    const control = await woken(seam, false);
    const refused = await woken(seam, true);
    expect(refused.plan.refused(), "the write was refused").toBe(3);
    expect(keyOf(refused.side, A), "A keyed").not.toBeNull();
    expect(keyOf(refused.side, B), "B keyed").not.toBeNull();
    await expect.poll(() => refused.side.current(B), { timeout: 20_000 }).toBe(true);
    expect(calls(refused.counts), "runner calls as without the refusal").toEqual(
      calls(control.counts),
    );
  });
});
