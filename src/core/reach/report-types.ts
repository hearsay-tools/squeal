import type { RelativePath } from "../types/common.js";
import { IMPACT_REPORT_VERSION, type ImpactReportV3 } from "./v3-types.js";

/*
 * Spec 015 D11: the report `squeal impact` prints, and `--json` gives in
 * this versioned shape. Version 3 (amended 2026-12-07, rows 015-134 and
 * 015-135) is `ImpactReportV3` (`v3-types.ts`): multi-path facts and
 * cuts, no single-path gateways and no advice. This file adds what the
 * report proposes.
 */

export const REACH_REPORT_VERSION = IMPACT_REPORT_VERSION;

/** What the report proposes; it starts nothing. */
export type Proposal =
  /** No daemon listed this worktree's test files yet: the whole answer (015-116, P9). */
  | {
      readonly kind: "start";
      readonly command: string;
      /** `baseline.onStart` runs the test files its lookups find no result for. */
      readonly runsMissing: boolean;
    }
  /** The listed test files have no recorded result: the whole answer. */
  | { readonly kind: "warmup"; readonly command: string; readonly testFiles: number | null }
  /** Some test files have no recorded seconds. */
  | { readonly kind: "seconds"; readonly command: string; readonly testFiles: number }
  /**
   * Coverage is off (option A). `stale`: the coverage the report reads is
   * older keys' records (row 015-134), a proxy until coverage is on.
   */
  | {
      readonly kind: "coverage";
      readonly keys: readonly string[];
      readonly command: string;
      readonly stale: boolean;
    }
  /**
   * Test files with recorded seconds and no coverage record at their current
   * keys (015-116, P7); some may read an older key's record (row 015-134).
   */
  | {
      readonly kind: "records";
      /** A forced checkpoint: the only run of a current result, about one run of the whole suite. */
      readonly command: string;
      /** Queues a run of a test file with no result at its inputs. */
      readonly retry: string;
      readonly testFiles: number;
      readonly share: number;
      /** With a result at their inputs: only `command` re-runs them. */
      readonly current: readonly RelativePath[];
      /** With no result at their inputs: `retry` runs each once. */
      readonly noResult: readonly RelativePath[];
    };

/** The report of `squeal impact` and its `--json`. */
export type ReachReport = ImpactReportV3<Proposal>;
