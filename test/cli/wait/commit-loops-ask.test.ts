import { describe, expect, it } from "vitest";
import { readUntilQueued, wakeCommit } from "../../../src/cli/commit-daemon/ask.js";
import type { CommitDaemonClient } from "../../../src/core/commit-side/client.js";
import type { CommitSetup } from "../../../src/core/types/commit-ask.js";
import type { RelativePath } from "../../../src/core/types/common.js";
import {
  ask,
  type Clock,
  client,
  clock,
  INSTALL,
  READY,
  STARTING,
  snap,
  TREE,
} from "./commit-loops-kit.js";

/*
 * Row 023-102 (card 3 cleanup, C3): stepped-clock pins for `wakeCommit` and
 * `readUntilQueued` (split from `commit-loops.test.ts`).
 */

const runWake = (d: CommitDaemonClient, by: number, c: Clock) => wakeCommit(d, TREE, by, c.ports);
const runRead = (
  d: CommitDaemonClient,
  owners: readonly string[] | undefined,
  askBy: number,
  by: number,
  c: Clock,
) => readUntilQueued(d, TREE, owners, askBy, by, c.ports);

describe("wakeCommit (row 023-102)", () => {
  it("false without reading on missing commitWake, past deadline, or refused wake", async () => {
    const c = clock();
    const by = c.start + 500;
    const absent = client({ noWake: true });
    expect(await runWake(absent.daemons, by, c)).toBe(false);
    expect(absent.reads).toEqual([]);

    const past = client({});
    expect(await runWake(past.daemons, c.start, c)).toBe(false);
    expect(await runWake(past.daemons, c.start - 1, c)).toBe(false);
    expect(past.wakes).toEqual([]);

    const ref = client({ wake: async () => "unknown request type" });
    expect(await runWake(ref.daemons, by, c)).toBe(false);
    expect(ref.wakes).toEqual([[TREE, by]]);
    expect(ref.reads).toEqual([]);

    const err = client({ wake: async () => new Error("refused") });
    expect(await runWake(err.daemons, by, c)).toBe(false);
    expect(err.reads).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("reads [] with deadline, pauses 250 ms capped, true on wakesEnded, false on error/deadline", async () => {
    const c = clock();
    const by = c.start + 400;
    const ok = client({
      wake: async () => 2,
      reads: [snap(), snap({ wakesEnded: 1 }), snap({ wakesEnded: 2 })],
    });
    expect(await runWake(ok.daemons, by, c)).toBe(true);
    expect(ok.reads).toEqual([
      [TREE, [], by],
      [TREE, [], by],
      [TREE, [], by],
    ]);
    expect(c.pauses).toEqual([250, 150]);

    const cErr = clock();
    expect(
      await runWake(client({ reads: ["socket closed"] }).daemons, cErr.start + 500, cErr),
    ).toBe(false);
    expect(
      await runWake(client({ reads: [new Error("eof")] }).daemons, cErr.start + 500, cErr),
    ).toBe(false);
    expect(cErr.pauses).toEqual([]);

    const cLate = clock();
    const late = client({ wake: async () => 2, reads: [snap({ wakesEnded: 1 })] });
    expect(await runWake(late.daemons, cLate.start + 350, cLate)).toBe(false);
    expect(cLate.pauses).toEqual([250, 100]);
    expect(late.reads).toHaveLength(3);
  });
});

describe("readUntilQueued (row 023-102)", () => {
  it("bounds reads by askBy, pauses 250 ms to deadline, ends on queued/failed or setup failed/changed", async () => {
    const c = clock();
    const askBy = c.start + 5_000;
    const done = [ask("o1", "queued"), ask("o2", "failed", "bad")];
    const incomplete = { p: ["a.test.ts" as RelativePath] };
    const f = client({
      reads: [
        snap({ setup: INSTALL, asks: [ask("o1", "waiting")] }),
        snap({ setup: READY, asks: [ask("o1", "selecting")] }),
        snap({ setup: READY, asks: done, incomplete, openFailed: "remote down" }),
      ],
    });
    const res = await runRead(f.daemons, ["o1"], askBy, c.start + 400, c);
    expect(res).toEqual({
      setup: READY,
      asks: done,
      problem: null,
      incomplete,
      openFailed: "remote down",
    });
    expect(f.reads).toEqual([
      [TREE, ["o1"], askBy],
      [TREE, ["o1"], askBy],
      [TREE, ["o1"], askBy],
    ]);
    expect(c.pauses).toEqual([250, 150]);

    const c2 = clock();
    const by = c2.start + 900;
    const failed: CommitSetup = { phase: "failed", text: "install failed" };
    const changed: CommitSetup = { phase: "changed", path: "a.ts" as RelativePath, by: "install" };
    const f1 = client({ reads: [snap({ setup: failed, asks: [ask("o1", "waiting")] })] });
    const r1 = await runRead(f1.daemons, undefined, by, by, c2);
    expect(r1).toEqual({ setup: failed, asks: [ask("o1", "waiting")], problem: null });
    expect(f1.reads).toEqual([[TREE, undefined, by]]);

    const f2 = client({ reads: [snap({ setup: changed, asks: [ask("o1", "selecting")] })] });
    const r2 = await runRead(f2.daemons, ["o1"], by, by, c2);
    expect(r2).toEqual({ setup: changed, asks: [ask("o1", "selecting")], problem: null });
    const rEmpty = await runRead(client({ reads: [snap()] }).daemons, undefined, by, by, c2);
    expect(rEmpty).toEqual({ setup: READY, asks: [], problem: null });
    expect(c2.pauses).toEqual([]);
  });

  it("reads once past deadline (bounded by askBy), returns last read at deadline, or problem", async () => {
    const c1 = clock();
    const askBy = c1.start + 2_000;
    const w = [ask("o1", "waiting")];
    const past = client({ reads: [snap({ setup: INSTALL, asks: w })] });
    const rPast = await runRead(past.daemons, ["o1"], askBy, c1.start - 50, c1);
    expect(rPast).toEqual({ setup: INSTALL, asks: w, problem: null });
    expect(past.reads).toEqual([[TREE, ["o1"], askBy]]);
    expect(c1.pauses).toEqual([]);

    const c2 = clock();
    const last = [ask("o1", "selecting")];
    const late = client({
      reads: [
        snap({ setup: INSTALL, asks: w }),
        snap({ setup: STARTING, asks: w }),
        snap({ setup: READY, asks: last }),
      ],
    });
    const rLate = await runRead(late.daemons, ["o1"], c2.start + 5_000, c2.start + 300, c2);
    expect(rLate).toEqual({ setup: READY, asks: last, problem: null });
    expect(c2.pauses).toEqual([250, 50]);

    for (const [ans, problem] of [
      ["daemon gone", "daemon gone"],
      [new Error("broken"), "Error: broken"],
    ] as const) {
      const r = await runRead(client({ reads: [ans] }).daemons, ["o1"], askBy, c1.start + 500, c1);
      expect(r).toEqual({ setup: null, asks: [], problem });
    }
  });
});
