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
  type ReadAnswer,
  STARTING,
  snap,
  TREE,
} from "./commit-loops-kit.js";

/*
 * Row 023-102 (card 3 cleanup, C3/C4): stepped-clock pins for `wakeCommit`
 * and `readUntilQueued`, one named case per end.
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
  it("false without reading when commitWake is absent", async () => {
    const c = clock();
    const absent = client({ noWake: true });
    expect(await runWake(absent.daemons, c.start + 500, c)).toBe(false);
    expect(absent.reads).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("false without reading at or past the deadline", async () => {
    const c = clock();
    const past = client({});
    expect(await runWake(past.daemons, c.start, c)).toBe(false);
    expect(await runWake(past.daemons, c.start - 1, c)).toBe(false);
    expect(past.wakes).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("false without reading on a refused wake", async () => {
    const c = clock();
    const by = c.start + 500;
    const ref = client({ wake: async () => "unknown request type" });
    expect(await runWake(ref.daemons, by, c)).toBe(false);
    expect(ref.wakes).toEqual([[TREE, by]]);
    expect(ref.reads).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("false without reading on a rejected wake", async () => {
    const c = clock();
    const err = client({ wake: async () => new Error("refused") });
    expect(await runWake(err.daemons, c.start + 500, c)).toBe(false);
    expect(err.reads).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("reads [] with deadline, pauses 250 ms capped, true once wakesEnded reaches wake", async () => {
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
  });

  it("false on a string read failure", async () => {
    const c = clock();
    expect(await runWake(client({ reads: ["socket closed"] }).daemons, c.start + 500, c)).toBe(
      false,
    );
    expect(c.pauses).toEqual([]);
  });

  it("false on a rejected read", async () => {
    const c = clock();
    expect(await runWake(client({ reads: [new Error("eof")] }).daemons, c.start + 500, c)).toBe(
      false,
    );
    expect(c.pauses).toEqual([]);
  });

  it("false at the deadline when wakesEnded stays below wake", async () => {
    const c = clock();
    const late = client({ wake: async () => 2, reads: [snap({ wakesEnded: 1 })] });
    expect(await runWake(late.daemons, c.start + 350, c)).toBe(false);
    expect(c.pauses).toEqual([250, 100]);
    expect(late.reads).toHaveLength(3);
  });
});

describe("readUntilQueued (row 023-102)", () => {
  it("bounds reads by askBy, pauses 250 ms to deadline, ends when every ask is queued or failed", async () => {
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
  });

  it("ends immediately on setup failed while asks wait", async () => {
    const c = clock();
    const by = c.start + 900;
    const failed: CommitSetup = { phase: "failed", text: "install failed" };
    const f = client({ reads: [snap({ setup: failed, asks: [ask("o1", "waiting")] })] });
    const r = await runRead(f.daemons, undefined, by, by, c);
    expect(r).toEqual({ setup: failed, asks: [ask("o1", "waiting")], problem: null });
    expect(f.reads).toEqual([[TREE, undefined, by]]);
    expect(c.pauses).toEqual([]);
  });

  it("ends immediately on setup changed while asks select", async () => {
    const c = clock();
    const by = c.start + 900;
    const changed: CommitSetup = { phase: "changed", path: "a.ts" as RelativePath, by: "install" };
    const f = client({ reads: [snap({ setup: changed, asks: [ask("o1", "selecting")] })] });
    const r = await runRead(f.daemons, ["o1"], by, by, c);
    expect(r).toEqual({ setup: changed, asks: [ask("o1", "selecting")], problem: null });
    expect(c.pauses).toEqual([]);
  });

  it("ends immediately when asks is empty", async () => {
    const c = clock();
    const by = c.start + 900;
    const r = await runRead(client({ reads: [snap()] }).daemons, undefined, by, by, c);
    expect(r).toEqual({ setup: READY, asks: [], problem: null });
    expect(c.pauses).toEqual([]);
  });

  it("reads once bounded by askBy even when deadline has passed", async () => {
    const c = clock();
    const askBy = c.start + 2_000;
    const w = [ask("o1", "waiting")];
    const past = client({ reads: [snap({ setup: INSTALL, asks: w })] });
    const rPast = await runRead(past.daemons, ["o1"], askBy, c.start - 50, c);
    expect(rPast).toEqual({ setup: INSTALL, asks: w, problem: null });
    expect(past.reads).toEqual([[TREE, ["o1"], askBy]]);
    expect(c.pauses).toEqual([]);
  });

  it("returns the last read at the deadline", async () => {
    const c = clock();
    const w = [ask("o1", "waiting")];
    const last = [ask("o1", "selecting")];
    const late = client({
      reads: [
        snap({ setup: INSTALL, asks: w }),
        snap({ setup: STARTING, asks: w }),
        snap({ setup: READY, asks: last }),
      ],
    });
    const rLate = await runRead(late.daemons, ["o1"], c.start + 5_000, c.start + 300, c);
    expect(rLate).toEqual({ setup: READY, asks: last, problem: null });
    expect(c.pauses).toEqual([250, 50]);
  });

  it.each<[string, ReadAnswer, string]>([
    ["string read failure", "daemon gone", "daemon gone"],
    ["rejected read", new Error("broken"), "Error: broken"],
  ])("returns problem on %s", async (_label, ans, problem) => {
    const c = clock();
    const r = await runRead(
      client({ reads: [ans] }).daemons,
      ["o1"],
      c.start + 2_000,
      c.start + 500,
      c,
    );
    expect(r).toEqual({ setup: null, asks: [], problem });
  });
});
