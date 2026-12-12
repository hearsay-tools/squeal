import { describe, expect, it } from "vitest";
import type { HostAdmission } from "../../../src/core/runner-host/remote/admission.js";
import { UNGRANTED } from "../../../src/core/runner-host/remote/admission.js";
import type { TierCapacity } from "../../../src/core/scheduler/capacity.js";
import { TierPermits } from "../../../src/core/scheduler/local-permits.js";
import type { LocalPermits, RunOptions } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, options, REF, setup } from "./lane-fixture.js";

/*
 * Row 021-46 (spec 021 D18 as amended 2026-12-07): the remote lane says
 * which background tiers go there (`RunnerTraits.backgroundRunsRemotely`),
 * so the scheduler starts them with no local permit, and remembers the
 * remote machine's last grant (`RunnerTraits.remoteGrant`). A tier the
 * scheduler started that way holds permits already away; every run the
 * lane keeps here waits for local permits first.
 */

/** A tier's permits started away, as `TierPermits.away` makes them: `back` answers `grant`. */
function awayPermits(grant: number | null = 3): LocalPermits & { readonly calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    away: () => calls.push("away"),
    back: async (signal) => {
      calls.push(signal === undefined ? "back" : "back with cancel");
      return grant;
    },
  };
}

describe("the remote lane's traits (row 021-46)", () => {
  it("answers true only for a file it sends there while ready, and keeps the inner runner's others", async () => {
    const s = await setup({ alwaysLocal: ["test/kept.test.ts"] });
    const kept = { project: "", path: "test/kept.test.ts" };
    expect(s.lane.traits.backgroundRunsRemotely(REF)).toBe(true);
    expect(s.lane.traits.promotedRunsRemotely(REF)).toBe(false);
    // `alwaysLocal` routes it here, so its tier takes local permits.
    expect(s.lane.traits.backgroundRunsRemotely(kept)).toBe(false);
    expect(s.lane.traits.tierWidth(REF, 5)).toBe(5);
    await s.lane.close();
    // A closed lane sends nothing there.
    expect(s.lane.traits.backgroundRunsRemotely(REF)).toBe(false);
  });

  it("routes promoted batches as edits and learns their checkpoint grant (011-499)", async () => {
    const s = await setup({
      lanes: ["edit"],
      alwaysLocal: ["test/local.test.ts"],
      admission: {
        admit: (ask) => {
          expect(ask.kind).toBe("checkpoint");
          return { grant: 1 };
        },
        claim: () => UNGRANTED,
        close: () => {},
      },
    });
    expect(s.lane.traits.promotedRunsRemotely(REF)).toBe(true);
    expect(s.lane.traits.promotedRunsRemotely({ ...REF, path: "test/local.test.ts" })).toBe(false);
    const permits = awayPermits();
    await s.lane.run([REF], options({ lane: "vitest", permits }));
    expect(permits.calls).toEqual(["away"]);
    expect(s.remoteRuns).toHaveLength(1);
    expect(s.lane.traits.remoteGrant(REF)).toBe(1);
    expect(s.lane.traits.backgroundRunsRemotely(REF)).toBe(false);
  });

  it("answers false while the lane is down under whenLost local, true under not-run", async () => {
    const local = await setup({ unreachable: () => true });
    expect(local.lane.traits.backgroundRunsRemotely(REF)).toBe(false);
    const notRun = await setup({ unreachable: () => true, whenLost: "not-run" });
    expect(notRun.lane.traits.backgroundRunsRemotely(REF)).toBe(true);
  });

  it("remembers the remote machine's last grant of a background run, not of an edit's", async () => {
    let grant = 5;
    const admission: HostAdmission = {
      admit: () => ({ grant }),
      claim: () => UNGRANTED,
      close: () => {},
    };
    const s = await setup({
      admission,
      admitEveryMs: 5,
      lanes: ["edit", "background"],
      remoteRun: async () => ({ ...REPORT, completedFiles: [REF] }),
    });
    expect(s.lane.traits.remoteGrant(REF)).toBeNull();
    await s.lane.run([REF], background({ permits: awayPermits() }));
    expect(s.lane.traits.remoteGrant(REF)).toBe(5);
    grant = 9;
    await s.lane.run([REF], options({ lane: "vitest", workers: 2 }));
    expect(s.lane.traits.remoteGrant(REF)).toBe(5);
    await s.lane.run([REF], background({ permits: awayPermits() }));
    expect(s.lane.traits.remoteGrant(REF)).toBe(9);
  });
});

describe("a run the lane keeps here waits for local permits first (row 021-46)", () => {
  it("runDirect: a tier whose files all stay here takes its permits back, and runs at that grant", async () => {
    const s = await setup({ alwaysLocal: ["test/a.test.ts"] });
    const permits = awayPermits(3);
    const report = await s.lane.run([REF], background({ permits }));
    expect(report.completedFiles).toEqual([REF]);
    expect(s.remoteRuns).toHaveLength(0);
    expect(permits.calls).toEqual(["back"]);
    const [here] = s.localRuns as RunOptions[];
    expect(here?.workers).toBe(3);
    expect(here !== undefined && "permits" in here).toBe(false);
  });

  it("runDirect: a run that does not go there (an edit's tier on a background lane) takes its permits back", async () => {
    const s = await setup({});
    const permits = awayPermits(2);
    await s.lane.run([REF], options({ lane: "vitest", permits }));
    expect(s.remoteRuns).toHaveLength(0);
    expect(permits.calls).toEqual(["back"]);
  });

  it("runDirect: a cancel during the wait for local permits ends the run with nothing run here", async () => {
    const s = await setup({ alwaysLocal: ["test/a.test.ts"] });
    const cancel = new AbortController();
    cancel.abort();
    const report = await s.lane.run(
      [REF],
      background({ permits: awayPermits(null), signal: cancel.signal }),
    );
    expect(report.completedFiles).toEqual([]);
    expect(s.localRuns).toHaveLength(0);
  });

  it("whenLost local, the lane down: the run here waits for its local permits", async () => {
    const s = await setup({ unreachable: () => true });
    const permits = awayPermits(2);
    const report = await s.lane.run([REF], background({ permits }));
    expect(report.completedFiles).toEqual([REF]);
    expect(s.remoteRuns).toHaveLength(0);
    expect(permits.calls[0]).toBe("back");
    expect((s.localRuns as RunOptions[])[0]?.workers).toBe(2);
  });

  it("runDirect: does not enter local adapter when cancelled after a positive real TierPermits grant (review 0.1.774 B3)", async () => {
    const s = await setup({ alwaysLocal: [REF.path] });
    const cancel = new AbortController();
    let released = 0;
    const capacity = {
      take: () => {
        queueMicrotask(() => cancel.abort());
        return {
          workers: 1,
          shrink: () => {},
          release: () => {
            released += 1;
          },
        };
      },
    } as unknown as TierCapacity;
    const permits = TierPermits.away(capacity, 1, 1);
    try {
      const report = await s.lane.run([REF], background({ permits, signal: cancel.signal }));
      expect(report.completedFiles).toEqual([]);
      expect(s.localRuns).toHaveLength(0);
    } finally {
      permits.release();
    }
    expect(released).toBe(1);
  });

  it("runDirect: does not enter local adapter when stop aborts after a positive real TierPermits grant (review 0.1.774 B3)", async () => {
    const s = await setup({ alwaysLocal: [REF.path] });
    const stop = new AbortController();
    let released = 0;
    const capacity = {
      take: () => {
        queueMicrotask(() => stop.abort());
        return {
          workers: 1,
          shrink: () => {},
          release: () => {
            released += 1;
          },
        };
      },
    } as unknown as TierCapacity;
    const permits = TierPermits.away(capacity, 1, 1);
    try {
      const report = await s.lane.run([REF], background({ permits, stop: stop.signal }));
      expect(report.completedFiles).toEqual([]);
      expect(s.localRuns).toHaveLength(0);
    } finally {
      permits.release();
    }
    expect(released).toBe(1);
  });

  it("runDirect: returns cancelled without entering local adapter when real TierPermits refuses until aborted (review 0.1.774 B3)", async () => {
    const s = await setup({ alwaysLocal: [REF.path] });
    const cancel = new AbortController();
    const capacity = {
      take: () => {
        queueMicrotask(() => cancel.abort());
        return "wait";
      },
    } as unknown as TierCapacity;
    const permits = TierPermits.away(capacity, 1, 1, 5);
    try {
      const report = await s.lane.run([REF], background({ permits, signal: cancel.signal }));
      expect(report.completedFiles).toEqual([]);
      expect(s.localRuns).toHaveLength(0);
    } finally {
      permits.release();
    }
  });
});
