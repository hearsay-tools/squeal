import type { ImportGraph } from "../store/import-graph.js";
import type { CheckMoment } from "../types/check-groups.js";
import type { EpochMs, RelativePath } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import type { DeclaredIndex } from "./declared.js";
import type {
  ModuleFacts,
  ReachCoverage,
  ReachEdit,
  ReachTestFile,
  StaleFallback,
} from "./types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): the `v: 3` shapes of
 * `squeal impact`, its multi-path facts and counterfactual cuts. The
 * engine (`multi-path.ts`, `cuts.ts`) is pure over an `ImpactSnapshot`.
 * Every seconds figure is recorded seconds; shares are fractions of the
 * window's `rerunSeconds`, 0 with none.
 */

export const IMPACT_REPORT_VERSION = 3;

/** One way an edit of a source file re-runs a test file. Every route of a pair is kept. */
export type RouteMechanism = "setup" | "declared" | "import" | "childProcess" | "runtimeRead";

export const ROUTE_MECHANISMS: readonly RouteMechanism[] = [
  "setup",
  "declared",
  "import",
  "childProcess",
  "runtimeRead",
];

/** Where the report's coverage came from: the current keys, older keys, both, or neither. */
export type CoverageSource = "current" | "stale" | "mixed" | "none";

/**
 * What a test file's coverage record says of one source it re-runs on,
 * strongest first. `outside`: no route of the pair loads it in the test's
 * own process (setup, declared, runtime read or child load only).
 */
export type PairCoverage =
  | "called"
  | "loadedOnly"
  | "notLoaded"
  | "outside"
  | "noRecord"
  | "unknown";

/** Strongest first: one multi-file edit that drops several pairs of a test file counts the first. */
export const PAIR_COVERAGE: readonly PairCoverage[] = [
  "called",
  "loadedOnly",
  "notLoaded",
  "outside",
  "noRecord",
  "unknown",
];

/** Seconds by coverage state, every state present. */
export type CoverageSplit = Record<PairCoverage, number>;

/** Test files whose coverage is the newest stored record at an older key, and when those were stored. */
export interface StaleCoverageSummary {
  readonly testFiles: number;
  readonly oldestAt: EpochMs;
  readonly newestAt: EpochMs;
}

/**
 * Row 015-128's fallback with coverage: non-null whenever a closure, a walk
 * or a coverage record was read at an older key. `oldestAt` and `newestAt`
 * span all three; `coverage` is present only when coverage fell back.
 */
export interface StaleFallbackV3 {
  readonly closures: number;
  readonly walks: number;
  readonly oldestAt: EpochMs;
  readonly newestAt: EpochMs;
  readonly coverage?: StaleCoverageSummary;
}

/** One test file as `v: 3` reads it. */
export interface ImpactTestFile extends ReachTestFile {
  /** The resolved test group that owns it (spec 019): its name and moment. */
  readonly group: { readonly name: string; readonly at: CheckMoment };
  /** Its `coverage` record is at its current key; false for an older key's record or none. */
  readonly coverageFresh: boolean;
}

/** A resolved test check group, as `--group` names it. */
export interface TestGroup {
  readonly name: string;
  readonly at: CheckMoment;
}

/** Everything the `v: 3` engine reads. `testFiles` holds every listed test file, manual ones included. */
export interface ImpactSnapshot {
  readonly testFiles: readonly ImpactTestFile[];
  readonly testGroups: readonly TestGroup[];
  readonly edits: readonly ReachEdit[];
  readonly coverage: ReachCoverage;
  readonly graph: ImportGraph | null;
  readonly modules: ModuleFacts;
  /** `inputs` compiled once over the present paths, by index in `testFiles`. */
  readonly declaredIndex: DeclaredIndex;
  readonly onStart: Policy["baseline"]["onStart"];
  readonly stale: StaleFallback | null;
  readonly staleCoverage: StaleCoverageSummary | null;
}

/** `--cut <from>` (`to` null: a node cut) or `--cut <from>:<to>` (an edge cut). */
export interface ImportCut {
  readonly from: RelativePath;
  readonly to: RelativePath | null;
}

/** Every cut flag of one simulation; they apply together. */
export interface CutSpec {
  readonly cuts: readonly ImportCut[];
  /** `--without-input`: input globs whose rules are dropped. */
  readonly withoutInputs: readonly string[];
  /** `--group <name>=<moment>`. */
  readonly groups: readonly TestGroup[];
}

export const NO_CUT: CutSpec = { cuts: [], withoutInputs: [], groups: [] };

/** The window's re-run seconds: every automatic group (`windowSeconds`), and those at `edit`. */
export interface WindowTotals {
  readonly windowSeconds: number;
  readonly editMomentSeconds: number;
}

/** One edited file a simulation drops pairs of, with the seconds its edits no longer re-run. */
export interface SimulatedFile {
  readonly path: RelativePath;
  /** Window seconds saved on edits of it; not additive across files of one edit. */
  readonly savedEditSeconds: number;
  readonly testFiles: number;
}

export interface SimulationResult {
  readonly spec: CutSpec;
  readonly before: WindowTotals;
  readonly after: WindowTotals;
  readonly saved: WindowTotals;
  /** Saved seconds by the strongest coverage state of the pairs each (edit, test file) dropped. */
  readonly byCoverage: {
    readonly windowSeconds: CoverageSplit;
    readonly editMomentSeconds: CoverageSplit;
  };
  /** Test files no longer re-run by at least one edit. */
  readonly testFiles: number;
  readonly topFiles: readonly SimulatedFile[];
}

export type CandidateKind = "import-edge" | "import-node" | "declared-input";

/** One exact candidate cut, as a lone `simulateCuts` scores it. */
export interface CandidateCut {
  readonly kind: CandidateKind;
  /** The importer, or the node; for a declared input, its input glob. */
  readonly from: string;
  /** An edge's target; `null` otherwise. */
  readonly to: RelativePath | null;
  /** For an import node: a module of imports and re-exports only. */
  readonly barrel?: boolean;
  /** For a declared input: the test glob of each entry that holds it, `null` for the list shape. */
  readonly tests?: readonly (string | null)[];
  readonly savedEditSeconds: number;
  readonly savedEditShare: number;
  /** Saved seconds per edit: of the window's edits, else of one edit of each top reach file. */
  readonly savedPerEditSeconds: number;
  readonly testFiles: number;
  readonly byCoverage: CoverageSplit;
}

/** One resolved test group's cost. */
export interface GroupFact {
  readonly name: string;
  readonly at: CheckMoment;
  /** At a moment other than `manual`: in the window's automatic suite. */
  readonly inSuite: boolean;
  readonly testFiles: number;
  readonly seconds: number;
  /** Seconds the window's edits re-ran of its test files (for a manual group: would re-run, as far as closures are known). */
  readonly editSeconds: number;
  readonly editShare: number;
}

/** How an observed route reaches its test files (row 015-128). */
export type ObserverMode = "observed path" | "broad test reader";

/** One observer group of a `runtimeRead` or `childProcess` bucket: facts, never advice. */
export interface ObserverFact {
  readonly mode: ObserverMode;
  /** The observed path, or the broad readers' group (`test/daemon/*`, or one test file). */
  readonly group: string;
  readonly testFiles: number;
  /** Window seconds of (edit, test file) pairs through it; not additive across groups. */
  readonly editSeconds: number;
  readonly editShare: number;
}

/** The window's re-run seconds of one mechanism. */
export interface BucketFact {
  readonly mechanism: RouteMechanism;
  /** Seconds of (edit, test file) re-runs with this mechanism among their routes. */
  readonly editSeconds: number;
  readonly editShare: number;
  /** Of them, re-runs this mechanism alone gave. */
  readonly exclusiveEditSeconds: number;
  readonly exclusiveEditShare: number;
  /** For `runtimeRead` and `childProcess`. */
  readonly observers?: readonly ObserverFact[];
}

/** Seconds by mechanism; a mechanism with none is absent. */
export type MechanismSplit = Partial<Record<RouteMechanism, number>>;

/** One source file's reach. */
export interface FileFact {
  readonly path: RelativePath;
  readonly testFiles: number;
  /** Recorded seconds one edit of it re-runs (automatic groups). */
  readonly seconds: number;
  readonly share: number;
  readonly edits: number;
  readonly editSeconds: number;
  readonly editShare: number;
  /** Seconds of test files with each mechanism among the pair's routes. */
  readonly mechanisms: MechanismSplit;
  /** Seconds of test files that mechanism alone reaches. */
  readonly exclusive: MechanismSplit;
  readonly coverage: CoverageSplit;
}

/** One test file's reach. */
export interface TestFileFact {
  readonly project: string;
  readonly path: RelativePath;
  readonly seconds: number | null;
  readonly sources: number;
  /** Of its sources, those its record says it calls; `null` without a record. */
  readonly called: number | null;
  readonly edits: number;
  /** Module paths it re-runs on outside its imports, setup and declared inputs. */
  readonly outside: number;
  readonly coverageFresh: boolean;
}

/** A named file: its routes, cuts and test files. */
export interface NamedFileFact extends FileFact {
  readonly cuts: readonly CandidateCut[];
  readonly tests: readonly {
    readonly project: string;
    readonly path: RelativePath;
    readonly seconds: number | null;
    readonly mechanisms: readonly RouteMechanism[];
    readonly coverage: PairCoverage;
  }[];
  readonly moreTests: number;
}

/** The `v: 3` report; `proposals` and paging are the report layer's (row 015-135). */
export interface ImpactReportV3<Proposal = unknown> {
  readonly v: typeof IMPACT_REPORT_VERSION;
  readonly history: boolean;
  readonly suite: {
    readonly testFiles: number;
    readonly seconds: number;
    readonly withoutSeconds: number;
    readonly withoutClosure: number;
    readonly leftOut: number;
  };
  readonly window: {
    readonly from: EpochMs;
    readonly to: EpochMs;
    readonly edits: number;
    readonly rerunSeconds: number;
    readonly editMomentSeconds: number;
  } | null;
  readonly stale: StaleFallbackV3 | null;
  readonly coverage: "on" | "off";
  readonly coverageSource: CoverageSource;
  readonly unmeasured: readonly string[];
  readonly edges: boolean;
  readonly notRecorded: number;
  readonly absent: number;
  readonly offset: number;
  readonly groups: readonly GroupFact[];
  readonly buckets: readonly BucketFact[];
  readonly cuts: readonly CandidateCut[];
  readonly totalCuts: number;
  readonly moreCuts: number;
  readonly byEdits: readonly FileFact[];
  readonly totalByEdits: number;
  readonly moreByEdits: number;
  readonly files: readonly FileFact[];
  readonly totalFiles: number;
  readonly moreFiles: number;
  readonly testFiles: readonly TestFileFact[];
  readonly totalTestFiles: number;
  readonly moreTestFiles: number;
  readonly named?: readonly NamedFileFact[];
  readonly simulation?: SimulationResult;
  readonly proposals: readonly Proposal[];
}
