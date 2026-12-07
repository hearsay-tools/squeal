import type { EpochMs, RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { ConfigKey } from "../types/runner-kinds.js";

/*
 * Spec 015 D11 (row 015-109): what `squeal impact` reads, as plain data. The
 * engine in this folder is pure over an `ImpactSnapshot` (`v3-types.ts`);
 * only `read.ts` touches the stores and the files.
 */

/**
 * What a test file's coverage record at its current key says (D8):
 * `unknown` with coverage off or a runner that gives no records (pytest),
 * `none` with no record at the current key.
 */
export type CoverageView =
  | { readonly kind: "unknown" }
  | { readonly kind: "none" }
  | {
      readonly kind: "record";
      /** Sources a function of which, other than the module's top level, ran. */
      readonly called: ReadonlySet<RelativePath>;
      /** Every source the record holds at confirmed bytes, called or not. */
      readonly loaded: ReadonlySet<RelativePath>;
      /** Sources the run executed whose bytes the record cannot confirm. */
      readonly unread: ReadonlySet<RelativePath>;
    };

/** One listed test file of the worktree. */
export interface ReachTestFile {
  readonly ref: TestFileRef;
  readonly runner: ConfigKey;
  /** False for a file of a group at `manual` (spec 019): it runs on no edit. */
  readonly inSuite: boolean;
  /** Recorded seconds: at its current key, else its newest result; `null` when none. */
  readonly seconds: number | null;
  /** It has a result at its current key (015-116, P7: `squeal retry` queues one that has none). */
  readonly current: boolean;
  /** Its trusted closure (`closureFor`); `null` when none is. */
  readonly closure: readonly RelativePath[] | null;
  /**
   * Paths a process it started imported (`observedDirect.`). Not
   * `observedModules.`, which holds every module its own worker loaded too
   * (row 015-128).
   */
  readonly childProcess: ReadonlySet<RelativePath>;
  /** Paths its runs read beyond its imports (`observed.`). */
  readonly runtimeRead: ReadonlySet<RelativePath>;
  readonly coverage: CoverageView;
}

/** One edit: a `watch` revision in which `HEAD` did not move, of any worktree. */
export interface ReachEdit {
  readonly at: EpochMs;
  readonly paths: readonly RelativePath[];
}

/** What the engine asks about a module; `read.ts` answers from its bytes. */
export interface ModuleFacts {
  /** A module of imports and re-exports only. */
  barrel(path: RelativePath): boolean;
  /** Whether the file exists in the worktree (015-116, P2: an absent import target is a leaf). */
  hasBytes(path: RelativePath): boolean;
}

/** The coverage policy as the report reads it. */
export interface ReachCoverage {
  /** `coverage.enabled` and `complexity.enabled` both on (`coverageOn`). */
  readonly on: boolean;
  readonly coverageEnabled: boolean;
  readonly complexityEnabled: boolean;
}

/**
 * Row 015-128: the test files that read their newest stored closure or walk,
 * at no current key of this worktree, and when those were stored.
 */
export interface StaleFallback {
  /** Test files whose closure is the newest stored one, not this worktree's. */
  readonly closures: number;
  /** Test files whose walk is the newest stored one, at another key. */
  readonly walks: number;
  readonly oldestAt: EpochMs;
  readonly newestAt: EpochMs;
}
