import { describe, expect, it } from "vitest";
import { NotRunError } from "../../../src/core/not-run.js";
import {
  cancelledRun,
  laneClosedError,
  notPlannedError,
  poolFullRun,
  remoteLostRun,
  remoteRefusedRun,
  remoteUnreachableRun,
  unboundPlanError,
  unboundRun,
  withRemoteRefused,
} from "../../../src/core/scheduler/placement/not-placed.js";
import type { RunReport } from "../../../src/core/types/runner.js";

/*
 * Row 026-80 (spec 026, research/run-placement.md slice 1): every "not run"
 * report or error built on a background run's path, with each cause's
 * expected report or error written out literally from the original sites.
 */

const COMPLETED_REPORT: RunReport = {
  end: "completed",
  durationMs: 12,
  completedFiles: [{ project: "unit", path: "src/a.test.ts" }],
  results: [],
  fileErrors: [],
  failure: null,
};

describe("not-placed (row 026-80)", () => {
  it("builds a lost-remote report under whenLost not-run", () => {
    expect(remoteLostRun("box", 3, "the host ended", "not-run")).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure:
        'remote box unreachable during the run of 3 files (the host ended); not run here (whenLost "not-run"); waits retry once box reconnects or run squeal retry',
      notRun: {
        kind: "remote-lost",
        remote: "box",
        files: 3,
        why: "the host ended",
        whenLost: "not-run",
      },
    });
  });

  it("builds a lost-remote report under whenLost local", () => {
    expect(remoteLostRun("box", 2, "the host ended", "local")).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: "remote box unreachable during the run of 2 files",
      notRun: {
        kind: "remote-lost",
        remote: "box",
        files: 2,
        why: "the host ended",
        whenLost: "local",
      },
    });
  });

  it("builds a full-pool report with and without counts", () => {
    expect(poolFullRun("box", { pool: "lan-1", counts: "2/2", whenFull: "not-run" })).toStrictEqual(
      {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "not-run"); not run here',
        notRun: {
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "2/2",
          whenFull: "not-run",
        },
      },
    );

    expect(poolFullRun("box", { pool: "lan-1", whenFull: "wait" })).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure:
        'remote box unreachable: pool lan-1 full, waiting for lease (whenFull "wait"); not run here',
      notRun: {
        kind: "pool-full",
        remote: "box",
        pool: "lan-1",
        whenFull: "wait",
      },
    });
  });

  it("builds an unreachable-remote report", () => {
    expect(remoteUnreachableRun("box")).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: 'remote box unreachable; not run here (whenLost "not-run")',
      notRun: { kind: "remote-unreachable", remote: "box" },
    });
  });

  it("builds a refused-remote report", () => {
    expect(remoteRefusedRun("box", "degraded disk: 12 MB/s")).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: 'remote box refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")',
      notRun: { kind: "remote-refused", remote: "box", why: "degraded disk: 12 MB/s" },
    });
  });

  it("attaches a refused-remote reason to an existing report", () => {
    expect(withRemoteRefused(COMPLETED_REPORT, "box", "tree differs")).toStrictEqual({
      ...COMPLETED_REPORT,
      failure: 'remote box refused (tree differs); not run here (whenLost "not-run")',
      notRun: { kind: "remote-refused", remote: "box", why: "tree differs" },
    });

    const partial: RunReport = {
      ...COMPLETED_REPORT,
      failure: "here: cancelled while it waited for permits",
      notRun: { kind: "cancelled" },
    };
    expect(withRemoteRefused(partial, "box", "tree differs")).toStrictEqual({
      ...COMPLETED_REPORT,
      failure:
        'here: cancelled while it waited for permits; remote box refused (tree differs); not run here (whenLost "not-run")',
      notRun: {
        kind: "several",
        reasons: [
          { kind: "cancelled" },
          { kind: "remote-refused", remote: "box", why: "tree differs" },
        ],
      },
    });
  });

  it("builds a cancelled-run report", () => {
    expect(cancelledRun()).toStrictEqual({
      end: "completed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: "cancelled while it waited for permits",
      notRun: { kind: "cancelled" },
    });
  });

  it("builds an unbound-run report", () => {
    expect(
      unboundRun(
        'stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run")',
        false,
      ),
    ).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure:
        'remote stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run"); not run here',
      notRun: {
        kind: "unbound",
        summary:
          'stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run")',
        waitsForLease: false,
        call: "run",
      },
    });

    expect(unboundRun("stack dormant: waiting for lease: local 2/2", true)).toStrictEqual({
      end: "crashed",
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: "remote stack dormant: waiting for lease: local 2/2; not run here",
      notRun: {
        kind: "unbound",
        summary: "stack dormant: waiting for lease: local 2/2",
        waitsForLease: true,
        call: "run",
      },
    });
  });

  it("builds an unbound-plan error", () => {
    const waiting = unboundPlanError("stack dormant: waiting for lease: local 2/2", true);
    expect(waiting).toBeInstanceOf(NotRunError);
    expect(waiting.message).toBe(
      "remote stack dormant: waiting for lease: local 2/2; not planned here",
    );
    expect(waiting.notRun).toStrictEqual({
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 2/2",
      waitsForLease: true,
      call: "plan",
    });

    const notWaiting = unboundPlanError("stack dormant: no pool free (local full 2/2)", false);
    expect(notWaiting).toBeInstanceOf(NotRunError);
    expect(notWaiting.message).toBe(
      "remote stack dormant: no pool free (local full 2/2); not planned here",
    );
    expect(notWaiting.notRun).toStrictEqual({
      kind: "unbound",
      summary: "stack dormant: no pool free (local full 2/2)",
      waitsForLease: false,
      call: "plan",
    });
  });

  it("builds a lane-closed error", () => {
    const error = laneClosedError("box");
    expect(error).toBeInstanceOf(NotRunError);
    expect(error.message).toBe("remote box: its lane closed; not planned here");
    expect(error.notRun).toStrictEqual({ kind: "lane-closed", remote: "box" });
  });

  it("builds a not-planned error for every state", () => {
    const notConnected = notPlannedError("box", {
      state: "not connected",
      why: "waiting to connect",
    });
    expect(notConnected).toBeInstanceOf(NotRunError);
    expect(notConnected.message).toBe(
      'remote box not connected (waiting to connect); not planned here (whenLost "not-run")',
    );
    expect(notConnected.notRun).toStrictEqual({
      kind: "not-planned",
      remote: "box",
      state: "not connected",
      why: "waiting to connect",
    });

    const refused = notPlannedError("box", { state: "refused", why: "disk full" });
    expect(refused).toBeInstanceOf(NotRunError);
    expect(refused.message).toBe(
      'remote box refused: disk full; not planned here (whenLost "not-run")',
    );
    expect(refused.notRun).toStrictEqual({
      kind: "not-planned",
      remote: "box",
      state: "refused",
      why: "disk full",
    });

    const unreachable = notPlannedError("box", {
      state: "unreachable",
      why: "the host ended",
      since: "2026-11-30T10:00:00.000Z",
    });
    expect(unreachable).toBeInstanceOf(NotRunError);
    expect(unreachable.message).toBe(
      'remote box unreachable since 2026-11-30T10:00:00.000Z (the host ended); not planned here (whenLost "not-run")',
    );
    expect(unreachable.notRun).toStrictEqual({
      kind: "not-planned",
      remote: "box",
      state: "unreachable",
      why: "the host ended",
      since: "2026-11-30T10:00:00.000Z",
    });
  });
});
