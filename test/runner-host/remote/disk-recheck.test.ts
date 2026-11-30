import { describe, expect, it } from "vitest";
import { RemoteRefusal } from "../../../src/core/runner-host/remote/connect.js";
import {
  DISK_RECHECK_MS,
  DiskRefusal,
  REPLACEMENT_BUDGET,
} from "../../../src/core/runner-host/remote/disk-recheck.js";
import { FreshMachine } from "../../../src/core/runner-host/remote/machine-share.js";
import { disk, slowShare } from "./command-machine-fixture.js";
import { until } from "./lane-fixture.js";

/*
 * Row 026-59 (#330; spec 026 D11): a slow disk's refusal holds until its
 * recheck is due, `DISK_RECHECK_MS` after the measurement; the next connect
 * then measures the disk again, so a disk that recovered is accepted. A
 * machine that sleeps on idle is replaced at most once per check and at most
 * `REPLACEMENT_BUDGET.count` times in any `REPLACEMENT_BUDGET.windowMs`.
 */

const MINUTE = 60_000;

/** A clock the test moves. */
function clock(start = 1_000_000) {
  let at = start;
  return { now: () => at, to: (ms: number) => (at = start + ms) };
}

/** A refusal that keeps the machine: no replacement follows it. */
const kept = (error: unknown) => error instanceof DiskRefusal && !(error instanceof FreshMachine);

describe("a refused disk measured again (row 026-59, #330)", () => {
  it("holds a refusal across reconnects until its recheck is due, then measures again and accepts a recovered disk", async () => {
    const t = clock();
    // The probe's 65 minutes: a machine that does not sleep, its disk slow, then healthy.
    const s = slowShare(
      { answer: { sleepOnIdle: false }, disks: [disk(24), disk(24), disk(0.5)] },
      t.now,
    );
    const first = (await s.check()).error;
    expect(kept(first)).toBe(true);
    expect((first as DiskRefusal).recheckAt).toBe(t.now() + DISK_RECHECK_MS);
    t.to(DISK_RECHECK_MS - 1);
    expect(kept((await s.check()).error)).toBe(true);
    expect(s.probes()).toBe(1);
    t.to(DISK_RECHECK_MS);
    const second = (await s.check()).error;
    expect(kept(second)).toBe(true);
    expect(s.probes()).toBe(2);
    expect((second as DiskRefusal).recheckAt).toBe(t.now() + DISK_RECHECK_MS);
    t.to(2 * DISK_RECHECK_MS);
    expect((await s.check()).error).toBeNull();
    expect(s.probes()).toBe(3);
    // Accepted for the rest of the incarnation: no measurement at each reconnect.
    t.to(65 * MINUTE);
    expect((await s.check()).error).toBeNull();
    expect(s.probes()).toBe(3);
    expect(s.calls()).toEqual(["acquire"]);
    expect(s.logs).toContainEqual(expect.stringMatching(/disk 0\.50 ms\/sync/));
  });

  it("measures a repeated refusal on its schedule, never more often, over 65 minutes of reconnects", async () => {
    const t = clock();
    const s = slowShare({ answer: { sleepOnIdle: false }, disks: [disk(24)] }, t.now);
    // The probe's demand: reconnects at the lane's backoff, 30 s to 10 min apart.
    for (const at of [0, 30, 90, 210, 510, 1_110, 1_710, 2_310, 2_910, 3_510, 3_900]) {
      t.to(at * 1000);
      expect(kept((await s.check()).error)).toBe(true);
    }
    // Measured at 0, 510 (due at 300), 1110 (due at 810), 1710, 2310, 2910, 3510 and 3900: never twice in 5 min.
    expect(s.probes()).toBe(8);
    expect(s.calls()).toEqual(["acquire"]);
  });

  it("replaces a slow machine that sleeps on idle once per check, and keeps a healthy replacement", async () => {
    const t = clock();
    const s = slowShare({ disks: [disk(40), disk(40), disk(40), disk(0.4)] }, t.now);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    // The fresh machine is slow too: refused, kept, and measured again when due.
    const second = (await s.check()).error;
    expect(kept(second)).toBe(true);
    expect(s.calls()).toEqual(["acquire", "release", "acquire"]);
    t.to(DISK_RECHECK_MS);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect((await s.check()).error).toBeNull();
    expect(s.calls()).toEqual(["acquire", "release", "acquire", "release", "acquire"]);
    expect(s.reasons()).toEqual(["worktree-removed", "worktree-removed"]);
    expect(s.probes()).toBe(4);
    expect(s.tracked()).toHaveLength(1);
  });

  it("stops replacing once the budget is spent, measures the kept machine on schedule, and replaces again an hour later", async () => {
    expect(REPLACEMENT_BUDGET).toEqual({ count: 2, windowMs: 60 * MINUTE });
    const t = clock();
    const s = slowShare({ disks: [disk(40)] }, t.now);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect(kept((await s.check()).error)).toBe(true);
    t.to(DISK_RECHECK_MS);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect(kept((await s.check()).error)).toBe(true);
    const replaced = ["acquire", "release", "acquire", "release", "acquire"];
    expect(s.calls()).toEqual(replaced);
    // Two replaced within the hour: the next checks measure the kept machine only.
    for (const minutes of [10, 15, 20, 55]) {
      t.to(minutes * MINUTE);
      const error = (await s.check()).error;
      expect(kept(error)).toBe(true);
    }
    expect(s.calls()).toEqual(replaced);
    expect(s.probes()).toBe(8);
    expect(s.logs).toContainEqual(
      expect.stringMatching(/kept: 2 of 2 replacements for a slow disk in the last hour spent/),
    );
    // The first replacement leaves the hour: one more is allowed.
    t.to(61 * MINUTE);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect(s.calls()).toEqual([...replaced, "release"]);
  });

  it("measures again at the wake after an idle release, whatever the recheck time", async () => {
    const t = clock();
    const s = slowShare({ disks: [disk(40), disk(40), disk(0.5)] }, t.now);
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect(kept((await s.check()).error)).toBe(true);
    // The idle sleep lets the lease go; the next reach claims the same machine and wakes it.
    t.to(MINUTE);
    expect((await s.share.sleep()).kind).toBe("slept");
    expect((await s.check()).error).toBeNull();
    expect(s.probes()).toBe(3);
    expect(s.calls()).toEqual(["acquire", "release", "acquire", "sleep", "wake"]);
  });

  it("measures again at the next reach after the idle timer let the lease go", async () => {
    // A real clock: the idle timer is a real one, here 60 ms.
    const s = slowShare({ disks: [disk(40), disk(40), disk(0.5)] }, undefined, {
      idleSleepMinutes: 0.001,
    });
    expect((await s.check()).error).toBeInstanceOf(FreshMachine);
    expect(kept((await s.check()).error)).toBe(true);
    await until(() => s.tracked()[0]?.status === "sleeping");
    expect(s.tracked()).toMatchObject([{ status: "sleeping", lease: null }]);
    expect((await s.check()).error).toBeNull();
    expect(s.probes()).toBe(3);
    expect(s.calls()).toEqual(["acquire", "release", "acquire", "sleep", "wake"]);
  });

  it("is still a RemoteRefusal, so the lane reads it as refused, not lost", () => {
    expect(new DiskRefusal("degraded disk", 1)).toBeInstanceOf(RemoteRefusal);
  });
});
