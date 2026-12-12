import { describe, expect, it } from "vitest";
import {
  type Candidate,
  type Idle,
  isIdle,
  planTiers,
  type QueueView,
} from "../../src/core/scheduler/tier-plan.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { type Row, type Table, tableOf } from "./tier-plan-table.js";

/*
 * Row 021-46 (spec 021 D18 as amended 2026-12-07): a backlog tier whose lane
 * sends it to the remote is picked at the remote machine's last grant, its
 * wall budget whole at that grant, not at this machine's offer and its
 * share of the local full width (row 011-418). Before the remote's first
 * grant it is picked at its full size. The table's runner runs a tier as
 * wide as its grant; its `timeoutMs` is 600 s, so the budget is 120 s.
 */

const rows = (count: number, ms: number): Row[] =>
  Array.from({ length: count }, (_, i) => ({ path: `b${i + 1}`, ms }));

/** The plan's first candidate over `table`, its view answering `remote` for the remote traits. */
function first(
  table: Table,
  remote?: { readonly runs: (ref: TestFileRef) => boolean; readonly grant: number | null },
): Candidate {
  const t = tableOf(table);
  const view: QueueView =
    remote === undefined
      ? t.view
      : { ...t.view, runsRemotely: remote.runs, remoteGrant: () => remote.grant };
  const step: Candidate | Idle = planTiers(view, t.asks).first;
  if (isIdle(step)) throw new Error(`no candidate: ${JSON.stringify(step)}`);
  return step;
}

describe("a remote backlog tier is picked at the remote's last grant (row 021-46)", () => {
  // Locally: an offer of 1 of 9 selects 13.3 s at one worker, six files of 2 s (row 011-418).
  const table: Table = { rows: rows(100, 20_000), offer: 1, fullWidth: 9 };

  it("here, the local offer's share; there, the remote grant with the budget whole", () => {
    const here = first(table);
    expect(here.width?.offer).toBe(1);
    expect(here.files).toHaveLength(1);
    const there = first(table, { runs: () => true, grant: 9 });
    expect(there.width?.offer).toBe(9);
    // At 9 workers 20 s files fill 120 s with 46 of them: 46 × 20 / 9 + 8/9 × 20 s ≤ 120 s.
    expect(there.files).toHaveLength(46);
  });

  it("before the remote's first grant, its full size with the budget whole", () => {
    const there = first(table, { runs: () => true, grant: null });
    // 200 workers, the backlog tier's size: all 100 files fit 120 s.
    expect(there.width?.offer).toBe(200);
    expect(there.files).toHaveLength(100);
  });

  it("a lane whose first file stays here is picked at the local offer", () => {
    const here = first(table, { runs: (ref) => ref.path !== "b1", grant: 9 });
    expect(here.width?.offer).toBe(1);
    expect(here.files).toHaveLength(1);
  });

  it("a batch keeps half the deadline at its remote grant, independent of the local offer", () => {
    const batch: Table = {
      rows: rows(10, 20_000).map((r) => ({ ...r, batch: 1 })),
      offer: 4,
      timeoutMs: 120_000,
    };
    const local = first(batch);
    expect(local.files).toHaveLength(9);
    const remote = first(batch, { runs: () => true, grant: 2 });
    expect(remote.width?.offer).toBe(2);
    expect(remote.files).toHaveLength(5);
    expect(remote.estimateMs).toBe(60_000);
    // One file routed here makes it a local ask, even after a remote head.
    const mixed = first(batch, { runs: (ref) => ref.path !== "b2", grant: 2 });
    expect(mixed.width?.offer).toBe(4);
    expect(mixed.files).toHaveLength(9);
  });
});
