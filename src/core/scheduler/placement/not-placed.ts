import { NotRunError, notRunReport, notRunText, withNotRun } from "../../not-run.js";
import type { NotPlannedCause, NotRunReason, PoolFull } from "../../types/not-run.js";
import type { RunReport } from "../../types/runner.js";

/*
 * Row 026-80 (spec 026, research/run-placement.md slice 1): the one builder
 * of every "not run" report or error on a background run's path. Imports
 * types and `src/core/not-run.ts` only, nothing from `runner-host/`.
 */

/** A `RunReport` for a run that was not placed: `failure` is the reason's sentence and `notRun` is set. */
export type NotPlacedReport = RunReport & {
  readonly failure: string;
  readonly notRun: NotRunReason;
};

function placedReport(reason: NotRunReason): NotPlacedReport {
  const report = notRunReport(reason);
  return { ...report, failure: report.failure ?? notRunText(reason), notRun: reason };
}

/** The remote was lost during a run of `files` test files. */
export function remoteLostRun(
  remote: string,
  files: number,
  why: string,
  whenLost: "not-run" | "local",
): NotPlacedReport {
  return placedReport({ kind: "remote-lost", remote, files, why, whenLost });
}

/** The bound pool is full at a reach under `whenFull: "wait"` or `"not-run"`. */
export function poolFullRun(remote: string, full: PoolFull): NotPlacedReport {
  return placedReport({ kind: "pool-full", remote, ...full });
}

/** The remote could not be reached before the run under `whenLost: "not-run"`. */
export function remoteUnreachableRun(remote: string): NotPlacedReport {
  return placedReport({ kind: "remote-unreachable", remote });
}

/** The remote refused the run under `whenLost: "not-run"`. */
export function remoteRefusedRun(remote: string, why: string): NotPlacedReport {
  return placedReport({ kind: "remote-refused", remote, why });
}

/** `report` with a partial refusal attached under `whenLost: "not-run"`. */
export function withRemoteRefused(report: RunReport, remote: string, why: string): RunReport {
  return withNotRun(report, { kind: "remote-refused", remote, why });
}

/**
 * A run cancelled while it waited for permits or a connect, before it
 * started anywhere: ended with no file completed, as a cancelled run does,
 * so the scheduler queues its files again.
 */
export function cancelledRun(): NotPlacedReport {
  return placedReport({ kind: "cancelled" });
}

/** A run reached an unbound pool router (`stackSummaryLine`, whether it waits for a lease). */
export function unboundRun(summary: string, waitsForLease: boolean): NotPlacedReport {
  return placedReport({ kind: "unbound", summary, waitsForLease, call: "run" });
}

/** A planning call reached an unbound pool router. */
export function unboundPlanError(summary: string, waitsForLease: boolean): NotRunError {
  return new NotRunError({ kind: "unbound", summary, waitsForLease, call: "plan" });
}

/** A planning call reached a closed remote lane or a stopping daemon. */
export function laneClosedError(remote: string): NotRunError {
  return new NotRunError({ kind: "lane-closed", remote });
}

/** A planning call the remote cannot take under `whenLost: "not-run"`. */
export function notPlannedError(remote: string, cause: NotPlannedCause): NotRunError {
  return new NotRunError({ kind: "not-planned", remote, ...cause });
}
