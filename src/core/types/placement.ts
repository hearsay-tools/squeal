import type { TestFileRef } from "./keys.js";
import type { PoolFull } from "./not-run.js";
import type { RunOptions, RunReport } from "./runner.js";

/*
 * Row 026-84 (spec 026, research/run-placement.md slice 3): the types of
 * run placement's seam. Types only, with no import from `runner-host/`.
 */

/** Fallback policy when a remote cannot take a run (mirrors `runner-host/remote/settings.ts`). */
export type PlacementWhenLost = "local" | "not-run";

/** One completed test file's remote coverage record, keyed by its test file (`RemoteRecord`). */
export interface PlacementCoverageRecord {
  readonly testFile: TestFileRef;
  readonly record: string;
}

/** What a tier's remote run came to (`remoteRun`). */
export type RemoteOutcome =
  | RunReport
  | { readonly refused: string }
  /** Row 026-24: the proven files' report, and the files the remote refused, with why. */
  | {
      readonly partial: RunReport;
      readonly refused: string;
      readonly files: readonly TestFileRef[];
    }
  | { readonly lost: RunReport }
  | { readonly cancelled: RunReport };

/** This machine, as run placement sees it. */
export interface LocalRunHost {
  /** A run that never goes remote: here, as the scheduler admitted it. */
  direct(files: readonly TestFileRef[], run: RunOptions): Promise<RunReport>;
  /** A run here in a named log directory (`"repository"` or `"here"`). */
  run(files: readonly TestFileRef[], run: RunOptions, dir: string): Promise<RunReport>;
}

/** The remote, as run placement sees it. */
export interface RemoteRunHost {
  /** Whether this run's tier may go remote. */
  takes(run: RunOptions): boolean;
  /** Refreshes the remote's repository state before a split. */
  refresh(): Promise<void>;
  /** What `run` awaits before its split; `null`: nothing. */
  beforeSplit(run: RunOptions): Promise<unknown> | null;
  /** Runs `files` on the remote; `null` when no remote host can take the run. */
  run(files: readonly TestFileRef[], run: RunOptions): Promise<RemoteOutcome | null>;
  /** The reason a reachable remote refused, from the host's state; `null`: not refused. */
  refusal(): string | null;
  /** A proven report was kept: the remote's counters reset. */
  kept(): void;
  /** `count` files left not run, and status told. */
  leftNotRun(count: number): void;
  /** D9: the coverage records recorded for a proven remote report. */
  coverage(report: RunReport): readonly PlacementCoverageRecord[];
}

/** The fallback policy, read at each use (D20.8). */
export interface PlacementPolicy {
  whenLost(): PlacementWhenLost;
  readonly full?: (() => Promise<PoolFull | null>) | undefined;
}

/** How a tier's files split between this machine and the remote, and the remote's guard. */
export interface PlacementRoute {
  split(files: readonly TestFileRef[]): {
    readonly here: readonly TestFileRef[];
    readonly there: readonly TestFileRef[];
  };
  guard(report: RunReport): readonly TestFileRef[];
}

/** What run placement needs from its two hosts, route, policy, and pure report helpers. */
export interface PlacementPorts {
  readonly target: string;
  readonly local: LocalRunHost;
  readonly there: RemoteRunHost;
  readonly route: PlacementRoute;
  readonly policy: PlacementPolicy;
  readonly log: (text: string) => void;
  readonly coverage?:
    | ((runId: string, records: readonly PlacementCoverageRecord[]) => void)
    | undefined;
  /** Appends `files` that did not run to `report`'s setup failure (`deferredTo`). */
  readonly deferredTo: (report: RunReport, files: readonly TestFileRef[]) => RunReport;
  /** Strips `files` from `report` so none of their results is stored (`withoutFiles`). */
  readonly withoutFiles: (report: RunReport, files: readonly TestFileRef[]) => RunReport;
  /** Filters coverage records to those of test files not in `without` (`recordsWithout`). */
  readonly recordsWithout: (
    records: readonly PlacementCoverageRecord[],
    without: readonly TestFileRef[],
  ) => PlacementCoverageRecord[];
}

/** One module on the scheduler's side that decides where a background run goes. */
export interface RunPlacement {
  /** `RunnerAdapter["run"]` of a lane: routed, run there, brought back here, or left not run. */
  run(files: readonly TestFileRef[], run: RunOptions): Promise<RunReport>;
}
