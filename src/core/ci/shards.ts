import { compare } from "../fs/compare.js";
import type { ResultsBundle } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { ShardPlan } from "./select-types.js";

/*
 * Spec 018 D38 (row 018-91): per-file duration estimates from the exports,
 * the plan's shard count, and longest-processing-time-first packing. One
 * runner at a time: the command refuses a sharded plan over two.
 */

/** `--max-shards` unless given. */
export const DEFAULT_MAX_SHARDS = 8;

/** A file's estimate when its project has no recorded duration at all. */
export const UNKNOWN_FILE_MS = 1000;

/** How the plan shards: `--shards`, or `--target-seconds` with `--max-shards`; neither, one. */
export type ShardRequest =
  | { readonly kind: "none" }
  | { readonly kind: "fixed"; readonly shards: number }
  | { readonly kind: "dynamic"; readonly targetSeconds: number; readonly maxShards: number };

/** A file's estimate, and whether it was recorded. */
export interface Estimate {
  readonly ms: number;
  readonly known: boolean;
}

const key = (project: ProjectName, path: RelativePath) => `${project}\0${path}`;

/**
 * Estimates from `bundles`: the newest export (by `createdAt`) that holds a
 * `kind: "file"` result for the file; else the 75th percentile of the file
 * durations of the newest export holding any for its project; else
 * `UNKNOWN_FILE_MS`.
 */
export function durationEstimator(
  bundles: readonly ResultsBundle[],
): (project: ProjectName, path: RelativePath) => Estimate {
  const newest = [...bundles].sort((a, b) => b.header.createdAt - a.header.createdAt);
  const files = new Map<string, number>();
  const perProject = new Map<ProjectName, number[]>();
  for (const bundle of newest) {
    const seen = new Map<ProjectName, number[]>();
    for (const result of bundle.results) {
      if (result.kind !== "file") continue;
      const id = key(result.project, result.testPath);
      if (!files.has(id)) files.set(id, result.durationMs);
      const list = seen.get(result.project) ?? [];
      list.push(result.durationMs);
      seen.set(result.project, list);
    }
    for (const [project, list] of seen) if (!perProject.has(project)) perProject.set(project, list);
  }
  const p75 = new Map<ProjectName, number>();
  for (const [project, list] of perProject) {
    const sorted = [...list].sort((a, b) => a - b);
    p75.set(project, sorted[Math.max(0, Math.ceil(sorted.length * 0.75) - 1)] as number);
  }
  return (project, path) => {
    const ms = files.get(key(project, path));
    if (ms !== undefined) return { ms, known: true };
    return { ms: p75.get(project) ?? UNKNOWN_FILE_MS, known: false };
  };
}

/**
 * The plan's shard count (D38). A full plan never has 0: `--shards`, else
 * `--max-shards` with `--target-seconds`, else 1. Otherwise `--shards` as
 * given; `--target-seconds` from the selected total, 0 when nothing is
 * selected; neither flag, 1 when anything is selected, else 0.
 */
export function shardCount(
  request: ShardRequest,
  full: boolean,
  selected: number,
  totalMs: number,
): number {
  if (request.kind === "fixed") return request.shards;
  if (full) return request.kind === "dynamic" ? request.maxShards : 1;
  if (selected === 0) return 0;
  if (request.kind === "none") return 1;
  const wanted = Math.ceil(totalMs / (request.targetSeconds * 1000));
  return Math.min(request.maxShards, Math.max(1, wanted));
}

/** One file to pack. */
export interface PackFile {
  readonly project: ProjectName;
  readonly path: RelativePath;
  readonly estimatedMs: number;
}

/**
 * Longest first into the least loaded shard, the lower index on a tie;
 * equal estimates in `(project, path)` order. Each shard lists its files in
 * `(project, path)` order.
 */
export function packShards(files: readonly PackFile[], count: number): ShardPlan[] {
  if (count <= 0) return [];
  const order = [...files].sort(
    (a, b) =>
      b.estimatedMs - a.estimatedMs || compare(a.project, b.project) || compare(a.path, b.path),
  );
  const loads = new Array<number>(count).fill(0);
  const bins: PackFile[][] = Array.from({ length: count }, () => []);
  for (const file of order) {
    let least = 0;
    for (let i = 1; i < count; i++) if ((loads[i] as number) < (loads[least] as number)) least = i;
    loads[least] = (loads[least] as number) + file.estimatedMs;
    (bins[least] as PackFile[]).push(file);
  }
  return bins.map((bin, i) => ({
    index: i + 1,
    count,
    estimatedMs: loads[i] as number,
    files: [...bin]
      .sort((a, b) => compare(a.project, b.project) || compare(a.path, b.path))
      .map(({ project, path }) => ({ project, path })),
  }));
}
