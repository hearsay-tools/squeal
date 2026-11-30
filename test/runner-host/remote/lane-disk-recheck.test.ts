import { describe, expect, it } from "vitest";
import { DISK_RECHECK_MS, DiskRefusal } from "../../../src/core/runner-host/remote/disk-recheck.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Review 0.1.676 B2 (row 026-59; spec 026 D11, D12.1): a slow disk's
 * refusal is connected again at its own recheck, `DISK_RECHECK_MS` after
 * its measurement, however many refusals came before; the connection
 * backoff, which grows with each loss, is for a remote that could not be
 * reached. The lane's report names that same time. Under `whenLost:
 * "not-run"` nothing runs here meanwhile.
 */

/** The lane's backoff as shipped: 30 s, 1, 2, 5, then 10 min. */
const BACKOFF = [30_000, 60_000, 120_000, 300_000, 600_000];
const MINUTE = 60_000;

type Mode = "disk" | "lost" | "ok";

async function lane() {
  const mode: { now: Mode } = { now: "disk" };
  const s = await setup({
    whenLost: "not-run",
    planning: "remote",
    eager: false,
    awaitConnect: true,
    backoffMs: BACKOFF,
    connectError: (at) => {
      if (mode.now === "disk") return new DiskRefusal("degraded disk", at + DISK_RECHECK_MS);
      return mode.now === "lost" ? new Error("ssh: connect timed out") : null;
    },
  });
  const start = s.now();
  return {
    ...s,
    mode,
    start,
    /** The lane's clock moved to `ms` after its start. */
    to: (ms: number) => s.advance(start + ms - s.now()),
    /** Demand for the lane's plan, as a named wait's listing asks; how many connects it made. */
    demand: async () => {
      const before = s.connects.length;
      await s.lane.testFiles().catch(() => []);
      return s.connects.length - before;
    },
  };
}

describe("a refused disk is connected again at its own recheck (review 0.1.676 B2)", () => {
  it("measures six consecutive refusals each at its 5-minute boundary, never a moment before", async () => {
    const s = await lane();
    expect(await s.demand()).toBe(1);
    expect(s.lane.report()).toMatchObject({
      state: "refused",
      nextCheckAt: s.start + DISK_RECHECK_MS,
    });
    for (let k = 1; k <= 6; k++) {
      const due = s.start + k * DISK_RECHECK_MS;
      s.to(k * DISK_RECHECK_MS - 1);
      expect(await s.demand()).toBe(0);
      expect(s.lane.report()).toMatchObject({ state: "refused", nextCheckAt: due });
      s.to(k * DISK_RECHECK_MS);
      expect(await s.demand()).toBe(1);
      expect(s.lane.report()).toMatchObject({
        state: "refused",
        reason: "degraded disk",
        nextCheckAt: due + DISK_RECHECK_MS,
      });
      const report = await s.lane.run([REF], background());
      expect(report.completedFiles).toEqual([]);
    }
    expect(s.connects).toHaveLength(7);
    expect(s.localRuns).toEqual([]);
  });

  it("keeps the backoff for a lost connection, then the disk's schedule after a recovery, and checks at once after a sleep", async () => {
    const s = await lane();
    // An outage first: the backoff grows with each loss.
    s.mode.now = "lost";
    expect(await s.demand()).toBe(1);
    expect(s.lane.report()).toMatchObject({ state: "unreachable" });
    s.to(30_000 - 1);
    expect(await s.demand()).toBe(0);
    s.to(30_000);
    expect(await s.demand()).toBe(1);
    s.to(90_000 - 1);
    expect(await s.demand()).toBe(0);
    // Recovery: the remote is reached and runs there.
    s.mode.now = "ok";
    s.to(90_000);
    expect(await s.demand()).toBe(1);
    expect(s.lane.report()).toMatchObject({ state: "ready" });
    expect((await s.lane.run([REF], background())).completedFiles).toEqual([REF]);
    // Slept, then woken onto a slow disk: refused, and measured again every 5 minutes.
    expect(await s.lane.sleep(async () => {})).toBe("slept");
    s.mode.now = "disk";
    const refusedAt = 10 * MINUTE;
    s.to(refusedAt);
    expect(await s.demand()).toBe(1);
    for (let k = 1; k <= 6; k++) {
      s.to(refusedAt + k * DISK_RECHECK_MS - 1);
      expect(await s.demand()).toBe(0);
      s.to(refusedAt + k * DISK_RECHECK_MS);
      expect(await s.demand()).toBe(1);
    }
    expect(s.lane.report()).toMatchObject({
      state: "refused",
      nextCheckAt: s.now() + DISK_RECHECK_MS,
    });
    // `squeal remote sleep` while refused: the next demand checks at once, and the disk recovered.
    expect(await s.lane.sleep(async () => {})).toBe("slept");
    s.mode.now = "ok";
    s.to(refusedAt + 6 * DISK_RECHECK_MS + MINUTE);
    expect(await s.demand()).toBe(1);
    expect(s.lane.report()).toMatchObject({ state: "ready" });
    // A loss after them backs off from its first step: the refusals counted no loss.
    s.mode.now = "lost";
    expect(await s.lane.sleep(async () => {})).toBe("slept");
    const lostAt = s.now();
    expect(await s.demand()).toBe(1);
    expect(s.lane.report()).toMatchObject({ state: "unreachable" });
    s.to(lostAt - s.start + 30_000 - 1);
    expect(await s.demand()).toBe(0);
    s.to(lostAt - s.start + 30_000);
    expect(await s.demand()).toBe(1);
    expect(s.localRuns).toEqual([]);
  });
});
