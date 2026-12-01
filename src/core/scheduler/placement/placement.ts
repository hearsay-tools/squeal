import { merge } from "../../daemon/composite-runner.js";
import type { TestFileRef } from "../../types/keys.js";
import type { PlacementPorts, RunPlacement } from "../../types/placement.js";
import type { RunOptions, RunReport } from "../../types/runner.js";
import {
  poolFullRun,
  remoteRefusedRun,
  remoteUnreachableRun,
  withRemoteRefused,
} from "./not-placed.js";

/*
 * Row 026-84 (spec 026, research/run-placement.md slice 3): the fallback
 * and split decisions of a remote lane, behind `PlacementPorts`. Moved
 * verbatim from `src/core/runner-host/remote/lane.ts` after row 026-83
 * with no promise hop changed. Imports nothing from `runner-host/`.
 */

/** One lane's run placement over a local host, a remote host, a route and a policy. */
export function createRunPlacement(ports: PlacementPorts): RunPlacement {
  const {
    target,
    local: localHost,
    there,
    route,
    policy,
    log,
    coverage,
    deferredTo,
    withoutFiles,
    recordsWithout,
  } = ports;

  /**
   * What the policy does with a background run the remote cannot take (D13):
   * `local` runs it here; `not-run` leaves it not run. Row 026-20 (lessons
   * D3): `refusal` is the reason a reachable remote refused it; absent, the
   * remote's own refusal says whether it refused or was not reached.
   */
  const instead = async (
    testFiles: readonly TestFileRef[],
    run: RunOptions,
    refusal?: string,
  ): Promise<RunReport> => {
    // D20.8: a full pool, not an outage, runs nothing here unless `whenFull` says so.
    const full =
      refusal === undefined && policy.full !== undefined
        ? await policy.full().catch(() => null)
        : null;
    // Read after the claim: a full pool's policy is the stack's `whenFull`.
    if (policy.whenLost() === "local") return localHost.run(testFiles, run, "here");
    there.leftNotRun(testFiles.length);
    if (full !== null) {
      const report = poolFullRun(target, full);
      log(`${report.failure}: ${testFiles.map((f) => f.path).join(", ")}`);
      return report;
    }
    const refusalWhy = refusal ?? there.refusal();
    return refusalWhy === null
      ? remoteUnreachableRun(target)
      : remoteRefusedRun(target, refusalWhy);
  };

  /**
   * Review 0.1.442 B4: nothing of a lost attempt is kept; under `local` its
   * files run here now, unless the tier was cancelled meanwhile; under
   * `not-run` they end unknown.
   */
  const lostTier = (lost: RunReport, testFiles: readonly TestFileRef[], run: RunOptions) => {
    const cancelled = run.signal?.aborted === true || run.stop?.aborted === true;
    if (policy.whenLost() === "local" && !cancelled) return instead(testFiles, run);
    if (policy.whenLost() === "not-run") {
      there.leftNotRun(testFiles.length);
    }
    return lost;
  };

  /**
   * A proven remote report, kept: D19.2's guard runs here its files that
   * failed there as not a Git repository, and D9 hands on the records of
   * the files whose results stand. Row 026-24: the files the remote
   * `refused` run here under `local`; under `not-run` they stay not run,
   * uncompleted, and the report's failure names why.
   */
  const kept = async (
    report: RunReport,
    run: RunOptions,
    refused?: { readonly refused: string; readonly files: readonly TestFileRef[] },
  ): Promise<RunReport> => {
    there.kept();
    const failed = route.guard(report);
    const records = recordsWithout(there.coverage(report), failed);
    if (records.length > 0) coverage?.(run.runId, records);
    if (failed.length > 0) {
      log(
        `remote ${target}: ${failed.map((f) => f.path).join(", ")} failed there as not a Git repository; running here`,
      );
    }
    const proven = failed.length === 0 ? report : withoutFiles(report, failed);
    const refusedFiles = refused?.files ?? [];
    // B3: the remote's own setup failure stands; the other files run in a later tier.
    if (proven.startupFailure !== undefined) {
      const later = [...failed, ...refusedFiles];
      return later.length === 0 ? proven : deferredTo(proven, later);
    }
    const runLocally = policy.whenLost() === "local";
    const again = runLocally ? [...failed, ...refusedFiles] : failed;
    const ran =
      again.length === 0
        ? proven
        : merge([
            { adapter: { name: `remote ${target}` }, report: proven },
            { adapter: { name: "here" }, report: await localHost.run(again, run, "here") },
          ]);
    if (refused === undefined || runLocally) return ran;
    there.leftNotRun(refusedFiles.length);
    const refusal = remoteRefusedRun(target, refused.refused);
    log(`${refusal.failure}: ${refusedFiles.map((f) => f.path).join(", ")}`);
    return withRemoteRefused(ran, target, refused.refused);
  };

  /** A background tier of files that may go remote: there when the remote takes it, else as D13 says. */
  const remoteTier = async (
    testFiles: readonly TestFileRef[],
    run: RunOptions,
  ): Promise<RunReport> => {
    const report = await there.run(testFiles, run);
    if (report === null) return instead(testFiles, run);
    if ("partial" in report) return kept(report.partial, run, report);
    if ("refused" in report) return instead(testFiles, run, report.refused);
    if ("cancelled" in report) return report.cancelled;
    if ("lost" in report) return lostTier(report.lost, testFiles, run);
    return kept(report, run);
  };

  const run = async (testFiles: readonly TestFileRef[], run: RunOptions): Promise<RunReport> => {
    // Review 0.1.619 B4: a run here opens the runner here, which gets each later invalidation.
    if (!there.takes(run)) return localHost.direct(testFiles, run);
    await there.refresh();
    const wait = there.beforeSplit(run);
    if (wait !== null) await wait;
    const split = route.split(testFiles);
    if (split.there.length === 0) return localHost.direct(testFiles, run);
    if (split.here.length === 0) return remoteTier(split.there, run);
    // D19.2: the repository's readers first, while the tier holds its local permits.
    const own = await localHost.run(split.here, run, "repository");
    // A `squeal stop` starts no further part: its files stay queued (D10, task 001-367).
    if (run.stop?.aborted === true) return own;
    // B3: its setup failure stands; the rest of the tier runs in a later one.
    if (own.startupFailure !== undefined) return deferredTo(own, split.there);
    return merge([
      { adapter: { name: "here" }, report: own },
      { adapter: { name: `remote ${target}` }, report: await remoteTier(split.there, run) },
    ]);
  };

  return { run };
}
