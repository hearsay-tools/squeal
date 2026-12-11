import { compare } from "../fs/compare.js";
import type { EnvironmentDescriptor } from "../keys/environment-descriptor.js";
import { compileTestPatterns } from "../keys/test-patterns.js";
import { OBSERVED_MAPS, type ResultsBundle } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { LoadedExport, SelectInput, TargetEnv } from "./select.js";
import { unsafeArgument } from "./select-format.js";
import { notKept, type Prover, type rulesOf } from "./select-keep.js";
import {
  type ProjectPlan,
  SELECT_REASONS,
  type SelectedFile,
  type SelectReason,
} from "./select-types.js";
import type { durationEstimator } from "./shards.js";

/*
 * Spec 018 D37 (row 018-91): one project's plan. Its test files at `--to`
 * (D36 patterns, else the exports' own list), the exports that may keep
 * them, and per file the keep rule; full, with every reason, when no export
 * may keep any, or when no export holding the project records patterns that
 * compile exactly (row 018-99: the exports' lists omit failed files).
 */

export interface ProjectContext {
  readonly project: ProjectName;
  readonly runner: string;
  readonly input: SelectInput;
  /** Why the whole plan is full; empty when it is not. */
  readonly planReasons: readonly string[];
  /** Per runner, the new project that makes it full. */
  readonly runnerFull: ReadonlyMap<string, string>;
  /** Per export, the trigger that lets it keep nothing. */
  readonly blocked: ReadonlyMap<LoadedExport, string>;
  readonly provers: ReadonlyMap<LoadedExport, Prover>;
  readonly estimate: ReturnType<typeof durationEstimator>;
  readonly toRules: ReturnType<typeof rulesOf>;
}

const MISSING = "missing-test-patterns";

/** A reason's code: `global-trigger: x` is `global-trigger`; an unknown text is `no-export`. */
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

/** D37: whether a project's descriptor fails an explicit target check; none recorded fails any. */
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

/** The project's test files at `--to`, the exports that may keep them, and why others may not. */
function survey(ctx: ProjectContext) {
  const { project, input } = ctx;
  const reasons: string[] = [...ctx.planReasons];
  const full = ctx.runnerFull.get(ctx.runner);
  if (full !== undefined) reasons.push(full);
  const usable: Prover[] = [];
  const universe = new Set<RelativePath>();
  const files = input.to?.files ?? new Map<RelativePath, string>();
  let holding = 0;
  let patterned = false;
  for (const e of input.exports) {
    const env = e.bundle?.environments.find((x) => x.project === project);
    if (env === undefined) continue;
    holding++;
    const patterns = env.testPatterns === undefined ? null : compileTestPatterns(env.testPatterns);
    const matcher = typeof patterns === "function" ? patterns : null;
    addTestFiles(universe, files, matcher ?? listedIn(e.bundle as ResultsBundle, project));
    const why = whyNot(e, ctx, env.descriptor, matcher !== null);
    if (why === null) {
      usable.push(ctx.provers.get(e) as Prover);
      // Review 0.1.792 N1: only an export that may keep files vouches for its patterns; a
      // blocked one's may be stale (its config or lockfile changed) and name too few files.
      if (matcher !== null) patterned = true;
    } else if (!reasons.includes(why)) reasons.push(why);
  }
  if (holding === 0) reasons.push("no-export");
  const unpatterned = failClosed(reasons, usable.length, patterned);
  const isFull = unpatterned || (reasons.length > 0 && forced(ctx, usable.length));
  return { paths: [...universe].sort(compare), usable, reasons, isFull };
}

/** Whether a reason makes the project full: a plan or runner reason, or no export may keep. */
function forced(ctx: ProjectContext, usable: number): boolean {
  return ctx.runnerFull.has(ctx.runner) || ctx.planReasons.length > 0 || usable === 0;
}

/**
 * Row 018-99, fail closed: when no export that may keep the project's files records patterns
 * that compile exactly, its universe rests on the exports' own lists (or a blocked export's
 * possibly stale patterns), which omit a file that failed at the export commit (`ci export`
 * leaves it out); so the project is full with `missing-test-patterns`. With no usable export
 * the project is full already, through the blocked exports' own reasons or `no-export`.
 */
function failClosed(reasons: string[], usable: number, patterned: boolean): boolean {
  if (usable === 0 || patterned) return false;
  if (!reasons.includes(MISSING)) reasons.push(MISSING);
  return true;
}

/** D37 item 3, without D36 patterns: the files the export ran, by path (a full plan's list). */
function listedIn(bundle: ResultsBundle, project: ProjectName): (path: RelativePath) => boolean {
  const listed = new Set(bundle.testFiles.filter((f) => f.project === project).map((f) => f.path));
  return (path) => listed.has(path);
}

function addTestFiles(
  universe: Set<RelativePath>,
  files: ReadonlyMap<RelativePath, string>,
  isTest: (path: RelativePath) => boolean,
): void {
  for (const path of files.keys()) if (isTest(path)) universe.add(path);
}

/** D37, D38: the project's plan. */
export function planProject(ctx: ProjectContext): ProjectPlan {
  const { project } = ctx;
  const { paths, usable, reasons, isFull } = survey(ctx);
  const selected: SelectedFile[] = [];
  const kept: RelativePath[] = [];
  let unknown = 0;
  const select = (path: RelativePath, reason: SelectReason) => {
    const { ms, known } = ctx.estimate(project, path);
    if (!known) unknown++;
    selected.push({ path, reason, estimatedMs: ms });
  };
  for (const path of paths) {
    if (isFull) {
      select(path, codeOf(reasons[0] as string));
      continue;
    }
    let first: SelectReason | null = null;
    const keeper = usable.find((p) => {
      const why = notKept(p, project, path, ctx.toRules);
      first ??= why;
      return why === null;
    });
    if (keeper !== undefined) kept.push(path);
    else select(path, first ?? "missing-from-export");
  }
  // D37 `--format args`: a path its runner cannot take as a literal argument runs everything.
  const cwd = cwdOf(ctx);
  const unsafe = selected.find((f) => unsafeArgument(ctx.runner, f.path, cwd));
  if (!isFull && unsafe !== undefined) {
    for (const path of kept) select(path, "unsafe-path");
    selected.sort((a, b) => compare(a.path, b.path));
    return finish(ctx, true, [`unsafe-path: ${unsafe.path}`], selected, [], unknown);
  }
  return finish(ctx, isFull, isFull ? reasons : [], selected, kept, unknown);
}

/** A `--project` no export holds (D37 item 5). */
export function unexported(project: ProjectName, runner: string): ProjectPlan {
  return {
    project,
    runner,
    full: true,
    reasons: ["no-export"],
    selected: [],
    kept: [],
    keptCount: 0,
    unknownDurations: 0,
  };
}

/** The project's `testPatterns.cwd` in the first export that records patterns. */
function cwdOf(ctx: ProjectContext): RelativePath | undefined {
  return ctx.input.exports
    .flatMap((e) => e.bundle?.environments ?? [])
    .find((env) => env.project === ctx.project && env.testPatterns !== undefined)?.testPatterns
    ?.cwd;
}

function finish(
  ctx: ProjectContext,
  full: boolean,
  reasons: readonly string[],
  selected: readonly SelectedFile[],
  kept: readonly RelativePath[],
  unknownDurations: number,
): ProjectPlan {
  const cwd = cwdOf(ctx);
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
  // D36: without patterns, an added file no closure names may be a test file nobody knows.
  if (!hasPatterns && e.comparison.addedPaths.length > 0) {
    const covered = new Set<RelativePath>();
    for (const f of (e.bundle as ResultsBundle).testFiles) {
      if (f.project !== ctx.project) continue;
      for (const path of f.closure?.paths ?? []) covered.add(path);
      for (const map of OBSERVED_MAPS) for (const path of f.observed[map] ?? []) covered.add(path);
    }
    if (e.comparison.addedPaths.some((path) => !covered.has(path))) return MISSING;
  }
  return null;
}
