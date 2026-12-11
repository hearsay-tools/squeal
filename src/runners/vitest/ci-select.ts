import type { ShardPick } from "../../core/ci/select-format.js";
import type { SelectPlan } from "../../core/ci/select-types.js";
import type { AbsolutePath } from "../../core/types/common.js";

/*
 * Spec 018 D39 (row 018-92): what `squeal ci record --select` hands the
 * Vitest hook (`ci-runtime/select-filter.cjs`), written to a private file
 * that `SELECT_VARIABLE` names. Only Vitest projects of the manifest count:
 * a `node:test` entry of the same name is another runner's.
 */

/** The variable naming the slice's file; the same name as `select-filter.cjs`'s. */
export const SELECT_VARIABLE = "SQUEAL_CI_SELECT";

/** The manifest's runner name of a Vitest project (the export descriptor's `runnerName`). */
const VITEST = "vitest";

/** The slice, as `select-filter.cjs` reads it. Keys are `<project>\0<relative path>`. */
export interface SelectSlice {
  readonly root: AbsolutePath;
  readonly shard: ShardPick | null;
  /** Proven kept: the run leaves them out. */
  readonly drop: readonly string[];
  /** Under a shard: each file the manifest places, with its shard's index. */
  readonly assigned: readonly (readonly [string, number])[];
}

const key = (project: string, path: string): string => `${project}\0${path}`;

/**
 * The slice of `plan` for shard `shard` (or the whole run) over `projects`
 * (every Vitest project of the plan when empty). `plan` `null`: the manifest
 * did not read, so nothing is left out, and a shard splits every spec by
 * hash. `null` when there is nothing to filter.
 */
export function selectSlice(
  plan: SelectPlan | null,
  shard: ShardPick | null,
  projects: readonly string[],
  root: AbsolutePath,
): SelectSlice | null {
  if (plan === null) return shard === null ? null : { root, shard, drop: [], assigned: [] };
  const inScope = new Set(
    plan.projects
      .filter((p) => p.runner === VITEST && (projects.length === 0 || projects.includes(p.project)))
      .map((p) => p.project),
  );
  const drop = plan.projects.flatMap((p) =>
    inScope.has(p.project) && !p.full ? p.kept.map((path) => key(p.project, path)) : [],
  );
  const assigned =
    shard === null
      ? []
      : plan.shards.flatMap((s) =>
          s.files
            .filter((f) => inScope.has(f.project))
            .map((f) => [key(f.project, f.path), s.index] as const),
        );
  return { root, shard, drop, assigned };
}

/**
 * D39: why `--shard` cannot run `plan`: its count is not the manifest's
 * shard count, when the manifest has shards; `null` when it can.
 */
export function shardMismatch(plan: SelectPlan, shard: ShardPick | null): string | null {
  if (shard === null || plan.shards.length === 0 || plan.shards.length === shard.count) {
    return null;
  }
  return `--shard ${shard.index}/${shard.count} disagrees with the manifest's ${plan.shards.length} shards`;
}
