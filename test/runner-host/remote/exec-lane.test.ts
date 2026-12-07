import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { ExecBeginOutcome } from "../../../src/core/types/daemon.js";
import { execMachine } from "./exec-fixture.js";
import { until } from "./lane-fixture.js";

/*
 * Row 030-03 (spec 030 D3, D4): `squeal exec` on a worktree's remote. The
 * begin reaches a machine no lane has reached, brings its tree to the
 * worktree's and marks it dirty; while the command runs no idle sleep takes
 * the machine; the end sweeps what the command left and lets the machine
 * idle again. A command whose hold ended frees the machine unswept.
 */

const remoteOf = (outcome: ExecBeginOutcome) => {
  if (outcome.placement !== "remote")
    throw new Error(`placed ${outcome.placement}: ${outcome.reason}`);
  return outcome;
};

describe("squeal exec on the remote (row 030-03)", () => {
  it("wakes a remote no lane reached, syncs and dirties its tree, and answers where it runs", async () => {
    const m = execMachine();
    expect(m.calls()).toEqual([]);
    const placed = remoteOf(
      (await m.remote.execBegin?.("t1")) ?? { placement: "local", reason: "" },
    );
    expect(m.calls()).toEqual(["acquire"]);
    expect(placed).toMatchObject({
      placement: "remote",
      machineId: "cmd:lan",
      pool: null,
      ssh: { destination: "dev@lan-box", args: expect.any(Array) },
      treeRoot: m.remoteRoot,
      nodeVersion: expect.stringMatching(/^v\d+\./),
      platform: process.platform,
    });
    expect(placed.envPath).toBe(process.env.PATH ?? "");
    // The worktree's files are there, and the tree is marked dirty before the command runs.
    expect(existsSync(join(m.remoteRoot, "src/a.ts"))).toBe(true);
    expect(m.owner().dirty).toBe(true);
    expect(m.opened.map((o) => o.runner)).toEqual(["vitest"]);
  });

  it("blocks the idle sleep past idleSleepMinutes until the end, then sleeps", async () => {
    // 0.005 minutes: 300 ms.
    const m = execMachine({ idleSleepMinutes: 0.005 });
    remoteOf((await m.remote.execBegin?.("t1")) as ExecBeginOutcome);
    await new Promise((resolve) => setTimeout(resolve, 900));
    expect(m.calls()).toEqual(["acquire"]);
    expect(await m.remote.sleepRemote()).toMatchObject({
      kind: "busy",
      reason: "a squeal exec command runs on it",
    });
    expect(await m.remote.execEnd?.("t1")).toEqual({ kind: "swept", deleted: 0 });
    await until(() => m.calls().includes("sleep"), 5_000);
    expect(m.calls()).toEqual(["acquire", "sleep"]);
  });

  it("sweeps what the command left and clears dirty at the end", async () => {
    const m = execMachine({ idleSleepMinutes: 0 });
    remoteOf((await m.remote.execBegin?.("t1")) as ExecBeginOutcome);
    writeFileSync(join(m.remoteRoot, "made-by-command.txt"), "x");
    expect(await m.remote.execEnd?.("t1")).toEqual({ kind: "swept", deleted: 1 });
    expect(existsSync(join(m.remoteRoot, "made-by-command.txt"))).toBe(false);
    expect(existsSync(join(m.remoteRoot, "src/a.ts"))).toBe(true);
    expect(m.owner().dirty).toBeUndefined();
    // A second end, or one of a token never begun, finds nothing.
    expect(await m.remote.execEnd?.("t1")).toMatchObject({ kind: "none" });
  });

  it("frees the machine of a command whose hold ended, and leaves its tree dirty", async () => {
    const m = execMachine({ idleSleepMinutes: 0.005 });
    remoteOf((await m.remote.execBegin?.("dead")) as ExecBeginOutcome);
    writeFileSync(join(m.remoteRoot, "left-by-crash.txt"), "x");
    // Still listed as live: machine stays busy past idleSleepMinutes.
    await m.remote.execReconcile?.(new Set(["dead"]));
    await new Promise((resolve) => setTimeout(resolve, 900));
    expect(m.calls()).toEqual(["acquire"]);
    // Once its hold disappears, reconcile frees the machine unswept and leaves dirty for D4 recovery.
    await m.remote.execReconcile?.(new Set());
    expect(m.logs.some((line) => line.includes("squeal exec dead: its hold ended"))).toBe(true);
    expect(await m.remote.execEnd?.("dead")).toMatchObject({ kind: "none" });
    await until(() => m.calls().includes("sleep"), 5_000);
    expect(m.owner().dirty).toBe(true);
    expect(existsSync(join(m.remoteRoot, "left-by-crash.txt"))).toBe(true);
  });

  it("refuses a second concurrent exec token without sweeping active files or clearing dirty (review 0.1.777 B2)", async () => {
    const m = execMachine({ idleSleepMinutes: 0 });
    remoteOf((await m.remote.execBegin?.("first")) as ExecBeginOutcome);
    writeFileSync(join(m.remoteRoot, "first-is-using-this.txt"), "still in use");

    const second = await m.remote.execBegin?.("second");
    expect(second).toMatchObject({
      placement: "refused",
      reason: expect.stringContaining("first"),
    });
    expect(existsSync(join(m.remoteRoot, "first-is-using-this.txt"))).toBe(true);
    expect(m.owner().dirty).toBe(true);

    // Ending the refused second token must not sweep or clear the first token's dirty mark.
    expect(await m.remote.execEnd?.("second")).toMatchObject({ kind: "none" });
    expect(existsSync(join(m.remoteRoot, "first-is-using-this.txt"))).toBe(true);
    expect(m.owner().dirty).toBe(true);

    // If the active first command now crashes, its dirty mark remains for D4 next-attach recovery.
    await m.remote.execReconcile?.(new Set());
    expect(m.owner().dirty).toBe(true);
    expect(existsSync(join(m.remoteRoot, "first-is-using-this.txt"))).toBe(true);

    // Once freed, a subsequent command can attach (sweeping the crashed residue) and run cleanly.
    remoteOf((await m.remote.execBegin?.("after-crash")) as ExecBeginOutcome);
    expect(existsSync(join(m.remoteRoot, "first-is-using-this.txt"))).toBe(false);
    expect(m.owner().dirty).toBe(true);
    expect(await m.remote.execEnd?.("after-crash")).toEqual({ kind: "swept", deleted: 0 });
    expect(m.owner().dirty).toBeUndefined();
  });

  it("admits only one of two simultaneous execBegin calls on the same tree (review 0.1.777 B2)", async () => {
    const m = execMachine({ idleSleepMinutes: 0 });
    const [a, b] = await Promise.all([m.remote.execBegin?.("a"), m.remote.execBegin?.("b")]);
    const placements = [a?.placement, b?.placement].sort();
    expect(placements).toEqual(["refused", "remote"]);
    const winner = a?.placement === "remote" ? "a" : "b";
    expect(await m.remote.execEnd?.(winner)).toEqual({ kind: "swept", deleted: 0 });
    expect(m.owner().dirty).toBeUndefined();
  });

  it("refuses a second begin of one token", async () => {
    const m = execMachine({ idleSleepMinutes: 0 });
    remoteOf((await m.remote.execBegin?.("t1")) as ExecBeginOutcome);
    await expect(m.remote.execBegin?.("t1")).rejects.toThrow(/has begun already/);
  });

  it("answers local under whenLost local, and refused under not-run, when the machine cannot be reached", async () => {
    const broken = {
      providerConfig: { acquire: ["false"], wake: ["false"], sleep: ["false"], release: ["false"] },
    };
    const local = execMachine({ ...broken, whenLost: "local" });
    expect(await local.remote.execBegin?.("t1")).toMatchObject({ placement: "local" });
    const refused = execMachine({ ...broken, whenLost: "not-run" });
    const outcome = (await refused.remote.execBegin?.("t1")) as ExecBeginOutcome;
    expect(outcome.placement).toBe("refused");
    // A refused begin keeps nothing busy: a later end finds nothing.
    expect(await refused.remote.execEnd?.("t1")).toMatchObject({ kind: "none" });
  });
});
