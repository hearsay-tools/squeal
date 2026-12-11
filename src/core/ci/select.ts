import { compare } from "../fs/compare.js";
import type { EnvironmentDescriptor } from "../keys/environment-descriptor.js";
import { compileTestGlob } from "../keys/test-patterns.js";
import type { ResultsBundle } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import {
  CONFIG_FILE,
  type Comparison,
  inputsOfConfig,
  isInvalid,
  type ToTree,
} from "./select-compare.js";
import { type Prover, prover, rulesOf } from "./select-keep.js";
import { type ProjectContext, planProject, unexported } from "./select-project.js";
import {
  type ExportSummary,
  type ProjectPlan,
  SELECT_FORMAT,
  type SelectPlan,
} from "./select-types.js";
import { durationEstimator, packShards, type ShardRequest, shardCount } from "./shards.js";

/*
 * Spec 018 D37, D38 (row 018-91): the stateless selector's pure core. It
 * reads decoded exports, what changed between each and `--to` (a commit
 * diff or `carryState`) and `--to`'s tree and config; it opens no store and
 * starts nothing. Every rule names no runner but by the export's own
 * descriptor, and every fallback is a full plan with a reason.
 */

/** The environment the selected tests run in (D37): flags or a Node pin; `null` unchecked. */
export interface TargetEnv {
  readonly node: string | null;
  readonly platform: string | null;
  readonly arch: string | null;
}

/** One export as the reader left it. */
export interface LoadedExport {
  readonly summary: ExportSummary;
  /** `null` when it could not be read or failed D14's checks. */
  readonly bundle: ResultsBundle | null;
  /** `null` when it cannot be compared with `--to` (`summary.ignored` says why). */
  readonly comparison: Comparison | null;
}

export interface SelectInput {
  /** `null` when `--to` is no commit here. */
  readonly to: ToTree | null;
  readonly exports: readonly LoadedExport[];
  /** Why the whole plan is full before any export is read (`shallow-history`, ...). */
  readonly fallback: readonly string[];
  readonly target: TargetEnv;
  /** `--runner`. */
  readonly runner: string | null;
  /** `--project`, empty for all. */
  readonly projects: readonly ProjectName[];
  readonly shards: ShardRequest;
}

const runnerOf = (d: EnvironmentDescriptor | null) => d?.runnerName ?? "unknown";

/** D37 item 1: per runner, the added path that names a project no export holds. */
function newProjects(exports: readonly LoadedExport[]): Map<string, string> {
  const found = new Map<string, string>();
  for (const { bundle, comparison } of exports) {
    if (bundle === null || comparison === null) continue;
    const cwds = new Map<string, Set<string>>();
    for (const env of bundle.environments) {
      const runner = runnerOf(env.descriptor);
      const set = cwds.get(runner) ?? new Set<string>();
      set.add(env.testPatterns === undefined ? "\0unknown" : (env.testPatterns.cwd ?? ""));
      cwds.set(runner, set);
    }
    const discovery = { ...bundle.projectDiscovery };
    if (cwds.has("vitest")) discovery.vitest ??= [];
    for (const [runner, globs] of Object.entries(discovery)) {
      if (found.has(runner)) continue;
      const hit = comparison.addedPaths.find(
        (path) =>
          (runner === "vitest" && /^vitest\.(?:config|workspace)\./.test(basename(path))) ||
          discovered(globs, path, cwds.get(runner) ?? new Set()),
      );
      if (hit !== undefined) found.set(runner, `new-project: ${hit}`);
    }
  }
  return found;
}

const basename = (path: string) => path.slice(path.lastIndexOf("/") + 1);

/** Whether `path` or a directory above it matches a discovery glob and is no known project. */
function discovered(globs: readonly string[], path: RelativePath, known: Set<string>): boolean {
  const candidates = [path];
  for (let i = path.indexOf("/"); i !== -1; i = path.indexOf("/", i + 1)) {
    candidates.push(path.slice(0, i));
  }
  for (const raw of globs) {
    const glob = raw.replace(/^\.\//, "").replace(/\/+$/, "");
    const match = compileTestGlob(glob, true);
    for (const at of candidates) {
      if (typeof match === "function" ? !match(at) : at !== path) continue;
      const dir = at === path ? path.slice(0, Math.max(0, path.lastIndexOf("/"))) : at;
      if (!known.has(dir)) return true;
    }
  }
  return false;
}

/** `--to`'s rules, or a plan reason when its config does not load. */
function toRulesOf(to: ToTree | null, planReasons: string[]): ReturnType<typeof rulesOf> {
  if (to === null) return [];
  const loaded = isInvalid(to.config) ? to.config.invalid : inputsOfConfig(to.config.config);
  if (typeof loaded !== "string") return rulesOf(loaded);
  planReasons.push(`global-trigger: ${CONFIG_FILE}`);
  return [];
}

/** Per export: the trigger that lets it keep nothing, else its prover. */
function prepare(exports: readonly LoadedExport[], toRules: ReturnType<typeof rulesOf>) {
  const blocked = new Map<LoadedExport, string>();
  const provers = new Map<LoadedExport, Prover>();
  for (const e of exports) {
    if (e.bundle === null || e.comparison === null) continue;
    const { trigger, inputs } = e.comparison;
    if (trigger !== null) blocked.set(e, trigger);
    else if (typeof inputs === "string") blocked.set(e, `global-trigger: ${CONFIG_FILE}`);
    else provers.set(e, prover(e.bundle, e.comparison, inputs, toRules));
  }
  return { blocked, provers };
}

/** The exported projects with their runner, first export first. */
function projectsOf(bundles: readonly ResultsBundle[]): Map<ProjectName, string> {
  const known = new Map<ProjectName, string>();
  for (const b of bundles) {
    for (const env of b.environments) {
      if (!known.has(env.project)) known.set(env.project, runnerOf(env.descriptor));
    }
  }
  return known;
}

/**
 * D37 items 1 and 5: the whole plan is full with no export, with a
 * `--runner` no export holds, or with a new project of a runner that has
 * none in scope (it would list nothing to run).
 */
function scopeReasons(
  input: SelectInput,
  known: ReadonlyMap<ProjectName, string>,
  runnerFull: ReadonlyMap<string, string>,
  planReasons: string[],
): void {
  const named = new Set(input.projects);
  if (known.size === 0 && planReasons.length === 0) planReasons.push("no-export");
  const runners = new Set(known.values());
  if (input.runner !== null && !runners.has(input.runner) && !planReasons.includes("no-export")) {
    planReasons.push("no-export");
  }
  for (const [runner, reason] of runnerFull) {
    const has = [...known].some(([p, r]) => r === runner && (named.size === 0 || named.has(p)));
    if (!has && (input.runner === null || input.runner === runner) && named.size === 0) {
      planReasons.push(reason);
    }
  }
}

/** The plan of `input` (D37, D38). */
export function planSelection(input: SelectInput): SelectPlan {
  const planReasons = [...input.fallback];
  const toRules = toRulesOf(input.to, planReasons);
  const bundles = input.exports.flatMap((e) => (e.bundle === null ? [] : [e.bundle]));
  const { blocked, provers } = prepare(input.exports, toRules);
  const runnerFull =
    planReasons.length > 0 ? new Map<string, string>() : newProjects(input.exports);
  const known = projectsOf(bundles);
  scopeReasons(input, known, runnerFull, planReasons);
  const named = new Set(input.projects);
  const estimate = durationEstimator(bundles);
  const shared = { input, planReasons, runnerFull, blocked, provers, estimate, toRules };
  const projects: ProjectPlan[] = [];
  for (const [project, runner] of [...known].sort(([a], [b]) => compare(a, b))) {
    if (input.runner !== null && input.runner !== runner) continue;
    if (named.size > 0 && !named.has(project)) continue;
    const ctx: ProjectContext = { ...shared, project, runner };
    projects.push(planProject(ctx));
  }
  for (const project of [...named].sort(compare)) {
    if (!known.has(project)) projects.push(unexported(project, input.runner ?? "unknown"));
  }
  return assemble(input, planReasons, projects, new Set([...blocked.keys(), ...provers.keys()]));
}

function assemble(
  input: SelectInput,
  planReasons: readonly string[],
  projects: readonly ProjectPlan[],
  used: ReadonlySet<LoadedExport>,
): SelectPlan {
  const full = planReasons.length > 0 || projects.some((p) => p.full);
  const files = projects.flatMap((p) =>
    p.selected.map((f) => ({ project: p.project, path: f.path, estimatedMs: f.estimatedMs })),
  );
  const totalMs = files.reduce((sum, f) => sum + f.estimatedMs, 0);
  const count = shardCount(input.shards, full, files.length, totalMs);
  const unchecked = input.target.node === null;
  return {
    format: SELECT_FORMAT,
    to: { commit: input.to?.commit ?? null },
    exports: input.exports.map((e) =>
      used.has(e) && unchecked ? { ...e.summary, envUnchecked: true } : e.summary,
    ),
    full,
    reasons: [...new Set([...planReasons, ...projects.flatMap((p) => p.reasons)])],
    projects,
    shards: packShards(files, count),
  };
}
