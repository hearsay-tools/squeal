import { isRecord } from "../fs/json.js";
import type { ResultsBundle } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";

/*
 * Spec 018 D37, D38 (row 018-91): the plan `squeal ci select` prints,
 * `squeal-select/1`, and what the stateless selector reads of an export
 * beyond `squeal-results/1`'s own fields (`carryState`, D40 item 1).
 */

export const SELECT_FORMAT = "squeal-select/1";

/**
 * Why a test file runs, in D37 item 4's order: the first that applies is
 * the one a plan names.
 */
export const SELECT_REASONS = [
  "new-file",
  "new-project",
  "missing-from-export",
  "closure",
  "observed",
  "listing",
  "declared-input",
  "runner-file",
  "global-trigger",
  "no-export",
  "environment-mismatch",
  "missing-test-patterns",
  "shallow-history",
  "export-commit-unavailable",
  // Row 018-91: a pytest path holding `[`, which pytest reads as a node id (D37 `--format args`).
  "unsafe-path",
] as const;
export type SelectReason = (typeof SELECT_REASONS)[number];

/** One test file the plan runs. */
export interface SelectedFile {
  readonly path: RelativePath;
  readonly reason: SelectReason;
  /** D38: the newest export's file duration, else the project's 75th percentile, else 1000. */
  readonly estimatedMs: number;
}

/** One project's plan. */
export interface ProjectPlan {
  readonly project: ProjectName;
  /** The export descriptor's runner name (`vitest`, `node-test`, ...); `unknown` without one. */
  readonly runner: string;
  /** Whether no export can keep any of its files: its runner's full command runs. */
  readonly full: boolean;
  /** Why it is full, with detail (`global-trigger: pnpm-lock.yaml`); empty when not. */
  readonly reasons: readonly string[];
  readonly selected: readonly SelectedFile[];
  /** D39: the proven-unchanged paths; never written to `$GITHUB_OUTPUT`. */
  readonly kept: readonly RelativePath[];
  readonly keptCount: number;
  /** Selected files whose duration no export recorded. */
  readonly unknownDurations: number;
  /** Where its test-file patterns are, relative to the root (`--relative-to-cwd`, `--format args`). */
  readonly cwd?: RelativePath;
}

/** One export the plan read, used or not. */
export interface ExportSummary {
  readonly commit: string | null;
  /** The `--export` file, or the results ref it came from. */
  readonly source: string;
  readonly squealVersion: string | null;
  readonly keyFormat: number | null;
  /** First parents from `merge-base(base, to)` to its commit; `null` off that walk or unknown. */
  readonly distance: number | null;
  /** D40: it carries a pull request's earlier passes. */
  readonly carry?: true;
  /** D37: compared through its `carryState`, its commit not in this clone. */
  readonly viaCarryState?: true;
  /** D37: no `--target-node`, `--match-runner-env` or Node pin file named a Node to check. */
  readonly envUnchecked?: true;
  /** Why the plan did not use it; absent when it did. */
  readonly ignored?: string;
}

/** One file of a shard. */
export interface ShardFile {
  readonly project: ProjectName;
  readonly path: RelativePath;
}

/** D38: one shard of the plan. */
export interface ShardPlan {
  readonly index: number;
  readonly count: number;
  readonly estimatedMs: number;
  readonly files: readonly ShardFile[];
}

/** The whole plan. */
export interface SelectPlan {
  readonly format: typeof SELECT_FORMAT;
  readonly to: { readonly commit: string | null };
  readonly exports: readonly ExportSummary[];
  /** True when any project in scope is full, or the plan fell back as a whole. */
  readonly full: boolean;
  readonly reasons: readonly string[];
  readonly projects: readonly ProjectPlan[];
  readonly shards: readonly ShardPlan[];
}

/**
 * Spec 018 D40 item 1: what an export written with `--carry` or
 * `--with-input-hashes` records of its checkout, so a reader can compare it
 * with `--to` after its commit is gone (row 018-93 writes it). Keys are
 * repository-relative.
 */
export interface CarryState {
  /** Per referenced path, its blob id; `null` when the path was absent. */
  readonly blobs: Readonly<Record<RelativePath, string | null>>;
  /** Per listing path (`dir/`, the root `./`), its tree id. */
  readonly trees: Readonly<Record<RelativePath, string>>;
  /** Every trigger-named path (`isTriggerPath`) at any depth, with its blob id. */
  readonly triggers: Readonly<Record<RelativePath, string>>;
  /** `configTriggerHash` of `squeal.config.json`. */
  readonly configHash: string;
  /** `squeal.config.json`'s `inputs`, `[]` when unset. */
  readonly policyInputs: PolicyInputs;
}

const isStrings = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((v) => typeof v === "string");

const isMapOf = (value: unknown, item: (v: unknown) => boolean): boolean =>
  isRecord(value) && Object.values(value).every(item);

/** The bundle's `carryState`, or `null` when it has none or it is malformed. */
export function carryStateOf(bundle: ResultsBundle): CarryState | null {
  const value = (bundle as { carryState?: unknown }).carryState;
  if (!isRecord(value)) return null;
  const inputs = value.policyInputs;
  const ok =
    isMapOf(value.blobs, (v) => v === null || typeof v === "string") &&
    isMapOf(value.trees, (v) => typeof v === "string") &&
    isMapOf(value.triggers, (v) => typeof v === "string") &&
    typeof value.configHash === "string" &&
    (isStrings(inputs) || isMapOf(inputs, isStrings));
  return ok ? (value as unknown as CarryState) : null;
}

/** D40: any `carry` but absent or `false` marks a carry export. */
export function isCarryExport(bundle: ResultsBundle): boolean {
  const carry = (bundle.header as { carry?: unknown }).carry;
  return carry !== undefined && carry !== false;
}
