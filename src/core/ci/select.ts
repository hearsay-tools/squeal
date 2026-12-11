import { compare } from "../fs/compare.js";
import type { EnvironmentDescriptor } from "../keys/environment-descriptor.js";
import { compileTestGlob, compileTestPatterns } from "../keys/test-patterns.js";
import { OBSERVED_MAPS, type ResultsBundle } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";
import {
  CONFIG_FILE,
  type Comparison,
  inputsOfConfig,
  isInvalid,
  type ToTree,
} from "./select-compare.js";
import { notKept, type Prover, prover, rulesOf } from "./select-keep.js";
import {
  type ExportSummary,
  type ProjectPlan,
  SELECT_FORMAT,
  SELECT_REASONS,
  type SelectedFile,
  type SelectPlan,
  type SelectReason,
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

const codeOf = (reason: string): SelectReason => {
  const code = reason.split(":")[0] as SelectReason;
  return SELECT_REASONS.includes(code) ? code : "no-export";
};

/** Whether `actual` (`v22.19.0`) is the `target` Node (`22`, `22.19`, `v22.19.0`). */
function sameNode(target: string, actual: string): boolean {
  const want = target.replace(/^v/, "").split(".");
  const have = actual.replace(/^v/, "").split(".");
  return want.every((part, i) => part === have[i]);
}

/** D37: whether a project's descriptor fails an explicit target check. */
function mismatched(descriptor: EnvironmentDescriptor | null, target: TargetEnv): boolean {
  const { node, platform, arch } = target;
  if (node === null && platform === null && arch === null) return false;
  if (descriptor === null) return true;
  return (
    (node !== null && !sameNode(node, descriptor.nodeVersion)) ||
    (platform !== null && platform !== descriptor.platform) ||
    (arch !== null && arch !== descriptor.arch)
  );
}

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

/** The plan of `input` (D37, D38). */
export function planSelection(input: SelectInput): SelectPlan {
  const { to } = input;
  const planReasons = [...input.fallback];
  let toInputs: PolicyInputs = [];
  if (to !== null) {
    const loaded = isInvalid(to.config) ? to.config.invalid : inputsOfConfig(to.config.config);
    if (typeof loaded === "string") planReasons.push(`global-trigger: ${CONFIG_FILE}`);
    else toInputs = loaded;
  }
  const toRules = rulesOf(toInputs);
  const bundles = input.exports.flatMap((e) => (e.bundle === null ? [] : [e.bundle]));
  // Per export: why it keeps nothing at all, and its prover.
  const blocked = new Map<LoadedExport, string>();
  const provers = new Map<LoadedExport, Prover>();
  for (const e of input.exports) {
    if (e.bundle === null || e.comparison === null) continue;
    const { trigger, inputs } = e.comparison;
    if (trigger !== null) blocked.set(e, trigger);
    else if (typeof inputs === "string") blocked.set(e, `global-trigger: ${CONFIG_FILE}`);
    else provers.set(e, prover(e.bundle, e.comparison, inputs, toRules));
  }
  const runnerFull =
    planReasons.length > 0 ? new Map<string, string>() : newProjects(input.exports);
  // The projects in scope, with their runner.
  const known = new Map<ProjectName, string>();
  for (const b of bundles) {
    for (const env of b.environments) {
      if (!known.has(env.project)) known.set(env.project, runnerOf(env.descriptor));
    }
  }
  const named = new Set(input.projects);
  const inScope = (project: ProjectName, runner: string) =>
    (input.runner === null || input.runner === runner) && (named.size === 0 || named.has(project));
  if (bundles.length === 0 && planReasons.length === 0) planReasons.push("no-export");
  if (input.runner !== null && ![...known.values()].includes(input.runner)) {
    if (!planReasons.includes("no-export")) planReasons.push("no-export");
  }
  for (const [runner, reason] of runnerFull) {
    const has = [...known].some(([p, r]) => r === runner && inScope(p, r));
    if (!has && (input.runner === null || input.runner === runner) && named.size === 0) {
      planReasons.push(reason);
    }
  }
  const estimate = durationEstimator(bundles);
  const projects: ProjectPlan[] = [];
  for (const [project, runner] of [...known].sort(([a], [b]) => compare(a, b))) {
    if (!inScope(project, runner)) continue;
    projects.push(
      planProject({
        project,
        runner,
        input,
        planReasons,
        runnerFull,
        blocked,
        provers,
        estimate,
        toRules,
      }),
    );
  }
  for (const project of [...named].sort(compare)) {
    if (known.has(project)) continue;
    const runner = input.runner ?? "unknown";
    projects.push({
      project,
      runner,
      full: true,
      reasons: ["no-export"],
      selected: [],
      kept: [],
      keptCount: 0,
      unknownDurations: 0,
    });
  }
  const full = planReasons.length > 0 || projects.some((p) => p.full);
  const files = projects.flatMap((p) =>
    p.selected.map((f) => ({ project: p.project, path: f.path, estimatedMs: f.estimatedMs })),
  );
  const totalMs = files.reduce((sum, f) => sum + f.estimatedMs, 0);
  const count = shardCount(input.shards, full, files.length, totalMs);
  const used = new Set([...blocked.keys(), ...provers.keys()]);
  const unchecked = input.target.node === null;
  return {
    format: SELECT_FORMAT,
    to: { commit: to?.commit ?? null },
    exports: input.exports.map((e) =>
      used.has(e) && unchecked ? { ...e.summary, envUnchecked: true } : e.summary,
    ),
    full,
    reasons: [...new Set([...planReasons, ...projects.flatMap((p) => p.reasons)])],
    projects,
    shards: packShards(files, count),
  };
}

interface ProjectContext {
  readonly project: ProjectName;
  readonly runner: string;
  readonly input: SelectInput;
  readonly planReasons: readonly string[];
  readonly runnerFull: ReadonlyMap<string, string>;
  readonly blocked: ReadonlyMap<LoadedExport, string>;
  readonly provers: ReadonlyMap<LoadedExport, Prover>;
  readonly estimate: ReturnType<typeof durationEstimator>;
  readonly toRules: ReturnType<typeof rulesOf>;
}

function planProject(ctx: ProjectContext): ProjectPlan {
  const { project, runner, input } = ctx;
  const to = input.to;
  const reasons: string[] = [...ctx.planReasons];
  const full = ctx.runnerFull.get(runner);
  if (full !== undefined) reasons.push(full);
  const usable: Prover[] = [];
  const universe = new Set<RelativePath>();
  const holding = input.exports.filter((e) =>
    e.bundle?.environments.some((env) => env.project === project),
  );
  for (const e of holding) {
    const bundle = e.bundle as ResultsBundle;
    const env = bundle.environments.find((x) => x.project === project);
    const patterns = env?.testPatterns === undefined ? null : compileTestPatterns(env.testPatterns);
    const matcher = typeof patterns === "function" ? patterns : null;
    if (to !== null && matcher !== null) {
      for (const path of to.files.keys()) if (matcher(path)) universe.add(path);
    } else if (to !== null) {
      for (const f of bundle.testFiles) {
        if (f.project === project && to.files.has(f.path)) universe.add(f.path);
      }
    }
    const why = whyNot(e, ctx, env?.descriptor ?? null, matcher !== null);
    if (why === null) usable.push(ctx.provers.get(e) as Prover);
    else if (!reasons.includes(why)) reasons.push(why);
  }
  if (holding.length === 0) reasons.push("no-export");
  const isFull =
    reasons.length > 0 && (full !== undefined || ctx.planReasons.length > 0 || usable.length === 0);
  const paths = [...universe].sort(compare);
  const selected: SelectedFile[] = [];
  const kept: RelativePath[] = [];
  let unknownDurations = 0;
  const select = (path: RelativePath, reason: SelectReason) => {
    const { ms, known } = ctx.estimate(project, path);
    if (!known) unknownDurations++;
    selected.push({ path, reason, estimatedMs: ms });
  };
  const projectReasons = isFull ? reasons : [];
  for (const path of paths) {
    if (isFull) {
      select(path, codeOf(reasons[0] as string));
      continue;
    }
    let first: SelectReason | null = null;
    let isKept = false;
    for (const p of usable) {
      const why = notKept(p, project, path, ctx.toRules);
      if (why === null) {
        isKept = true;
        break;
      }
      first ??= why;
    }
    if (isKept) kept.push(path);
    else select(path, first ?? "missing-from-export");
  }
  const unsafe = runner === "pytest" ? selected.find((f) => f.path.includes("[")) : undefined;
  if (!isFull && unsafe !== undefined) {
    for (const path of kept) select(path, "unsafe-path");
    selected.sort((a, b) => compare(a.path, b.path));
    return finish(ctx, true, [`unsafe-path: ${unsafe.path}`], selected, [], unknownDurations);
  }
  return finish(ctx, isFull, projectReasons, selected, kept, unknownDurations);
}

function finish(
  ctx: ProjectContext,
  full: boolean,
  reasons: readonly string[],
  selected: readonly SelectedFile[],
  kept: readonly RelativePath[],
  unknownDurations: number,
): ProjectPlan {
  const cwd = ctx.input.exports
    .flatMap((e) => e.bundle?.environments ?? [])
    .find((env) => env.project === ctx.project && env.testPatterns !== undefined)
    ?.testPatterns?.cwd;
  return {
    project: ctx.project,
    runner: ctx.runner,
    full,
    reasons,
    selected,
    kept,
    keptCount: kept.length,
    unknownDurations,
    ...(cwd === undefined ? {} : { cwd }),
  };
}

/** Why export `e` can keep no file of the project, or `null` when it may. */
function whyNot(
  e: LoadedExport,
  ctx: ProjectContext,
  descriptor: EnvironmentDescriptor | null,
  hasPatterns: boolean,
): string | null {
  if (e.comparison === null) return e.summary.ignored ?? "export-commit-unavailable";
  const blocked = ctx.blocked.get(e);
  if (blocked !== undefined) return blocked;
  if (mismatched(descriptor, ctx.input.target)) return "environment-mismatch";
  if (!hasPatterns && e.comparison.addedPaths.length > 0) {
    const covered = new Set<RelativePath>();
    for (const f of (e.bundle as ResultsBundle).testFiles) {
      if (f.project !== ctx.project) continue;
      for (const path of f.closure?.paths ?? []) covered.add(path);
      for (const map of OBSERVED_MAPS) for (const path of f.observed[map] ?? []) covered.add(path);
    }
    if (e.comparison.addedPaths.some((path) => !covered.has(path))) return "missing-test-patterns";
  }
  return null;
}
