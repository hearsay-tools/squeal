import { describe, expect, it, vi } from "vitest";
import { createAndAdoptRemote } from "../../../src/core/daemon/runner-assembly/remote.js";
import { healsOnRecovery, storedNotRun } from "../../../src/core/not-run.js";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import { recordVerifiedMachine } from "../../../src/core/runner-host/remote/machine-record.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import type { EpochMs, RevisionNumber } from "../../../src/core/types/common.js";
import type { NotRunReason } from "../../../src/core/types/not-run.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { createFakeHost, createFakeRemote } from "./host.js";

/*
 * Row 026-108 S2 (#352): the daemon's remote wiring. `outageBefore` says,
 * once, whether the store holds a file an earlier daemon's outage left not
 * run for a reason that heals at recovery; the lane then calls
 * `onRecovered` at its first ready connect (`lane-outage-before.test.ts`).
 * A recovery asked before the daemon made its scheduler is asked again
 * once it has one.
 */

const IMPORTS = { createDaemonRemote, healsOnRecovery, recordVerifiedMachine, storedNotRun };
const LOST: NotRunReason = {
  kind: "remote-lost",
  remote: "agent37",
  files: 1,
  why: "the host ended",
  whenLost: "not-run",
};
const CLOSED: NotRunReason = { kind: "lane-closed", remote: "agent37" };

function wired(scheduler: () => { requeueUnknown: () => Promise<number> } | null) {
  const harness = createFakeHost({ overrides: { scheduler: scheduler as never } });
  const fake = createFakeRemote();
  createAndAdoptRemote(
    harness.host,
    new RunnerGate(() => DEFAULT_POLICY),
    () => {},
    IMPORTS,
    fake.factory,
  );
  const options = fake.getLastOptions();
  if (options === null) throw new Error("no remote made");
  return { ...harness, options };
}

const unknownRun = (reason: NotRunReason) => ({
  testFiles: [{ project: "", path: "test/a.test.ts" as never }],
  reason: "not run",
  runId: null,
  notRun: reason,
});

describe("an earlier daemon's outage (row 026-108 S2)", () => {
  it("is read once from the store: true with a reason that heals at recovery", () => {
    const { store, host, options } = wired(() => null);
    store.failures.recordUnknownRuns(
      host.opened.worktreeId,
      1 as RevisionNumber,
      [unknownRun(LOST)],
      1 as EpochMs,
    );
    expect(options.outageBefore?.()).toBe(true);
    // Once: a later lane's first ready connect does not recover it again.
    expect(options.outageBefore?.()).toBe(false);
  });

  it("is false with no such file, or one not run for another reason", () => {
    const empty = wired(() => null);
    expect(empty.options.outageBefore?.()).toBe(false);
    const other = wired(() => null);
    other.store.failures.recordUnknownRuns(
      other.host.opened.worktreeId,
      1 as RevisionNumber,
      [unknownRun(CLOSED)],
      1 as EpochMs,
    );
    expect(other.options.outageBefore?.()).toBe(false);
  });
});

describe("a recovery before the daemon made its scheduler (row 026-108 S2)", () => {
  it("is asked again each second until the scheduler is there", async () => {
    vi.useFakeTimers();
    try {
      let requeues = 0;
      let made = false;
      const scheduler = {
        requeueUnknown: async () => {
          requeues++;
          return 1;
        },
      };
      const { options, logs } = wired(() => (made ? scheduler : null));
      options.onRecovered?.();
      await vi.advanceTimersByTimeAsync(2_500);
      expect(requeues).toBe(0);
      made = true;
      await vi.advanceTimersByTimeAsync(1_000);
      expect(requeues).toBe(1);
      expect(logs).toContain("remote recovery: re-queued 1 unknown test file(s)");
      await vi.advanceTimersByTimeAsync(5_000);
      expect(requeues).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });
});
