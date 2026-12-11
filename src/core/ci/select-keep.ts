import { isInputList } from "../keys/closure.js";
import { createInputMatcher } from "../keys/glob.js";
import type { ExportedTestFile, ResultsBundle } from "../store/transfer-bundle.js";
import { OBSERVED_MAPS } from "../store/transfer-bundle.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";
import type { Comparison } from "./select-compare.js";
import type { SelectReason } from "./select-types.js";

/*
 * Spec 018 D37 item 4 (row 018-91): whether one export proves one test file
 * unchanged at `--to`, or the first reason it does not.
 */

/** One rule of `inputs`: the test files it applies to, and its ordered globs. */
interface Rule {
  readonly applies: (path: RelativePath) => boolean;
  readonly globs: readonly string[];
  readonly matches: (path: RelativePath) => boolean;
}

/** Each rule of `inputs` (D35): the list applies to every file, a map entry to its key's files. */
export function rulesOf(inputs: PolicyInputs): readonly Rule[] {
  if (isInputList(inputs)) {
    return [{ applies: () => true, globs: inputs, matches: createInputMatcher(inputs) }];
  }
  return Object.entries(inputs).map(([testGlob, globs]) => ({
    applies: createInputMatcher([testGlob]),
    globs,
    matches: createInputMatcher(globs),
  }));
}

/** The ordered glob lists of the rules applying to `path`, in rule order, as one text. */
export function appliedLists(rules: readonly Rule[], path: RelativePath): string {
  return JSON.stringify(rules.filter((r) => r.applies(path)).map((r) => r.globs));
}

/** One usable export, prepared for the keep rule. */
export interface Prover {
  readonly bundle: ResultsBundle;
  readonly comparison: Comparison;
  /** Its test files with a passing entry (`passingFiles`), by `project\0path`. */
  readonly files: ReadonlyMap<string, ExportedTestFile>;
  /** Its `inputs`' rules. */
  readonly rules: readonly Rule[];
  /** Per `--to` rule (same order as `toRules`), whether a changed path matches it. */
  readonly toRuleChanged: readonly boolean[];
  /** Per project, the runner or start-up path that changed, if any. */
  readonly runnerChanged: ReadonlyMap<ProjectName, RelativePath | null>;
}

export const fileKey = (project: ProjectName, path: RelativePath) => `${project}\0${path}`;

/**
 * D37 item 4 (review 0.1.787 B1): the test files `bundle` proves passed: a
 * `kind: "file"` pass at the file's own key, and no result under the file
 * that failed or sits at another key. A test the project skips inside a
 * passing file keeps it (the coordinator, 2026-12-11); a skipped file, or
 * closure metadata with no such result, proves nothing.
 */
export function passingFiles(bundle: ResultsBundle): Map<string, ExportedTestFile> {
  const entries = new Map(bundle.testFiles.map((f) => [fileKey(f.project, f.path), f] as const));
  const passed = new Set<string>();
  const unproven = new Set<string>();
  for (const result of bundle.results) {
    const id = fileKey(result.project, result.testPath);
    const entry = entries.get(id);
    if (entry === undefined) continue;
    const outcome: string = result.outcome;
    if (result.key !== entry.key || (outcome !== "pass" && outcome !== "skip")) unproven.add(id);
    else if (result.kind === "file" && outcome === "pass") passed.add(id);
  }
  for (const id of entries.keys()) if (!passed.has(id) || unproven.has(id)) entries.delete(id);
  return entries;
}

/** The prover of `bundle` under `comparison`, against `--to`'s rules. */
export function prover(
  bundle: ResultsBundle,
  comparison: Comparison,
  inputs: PolicyInputs,
  toRules: readonly Rule[],
): Prover {
  const files = passingFiles(bundle);
  const runnerChanged = new Map<ProjectName, RelativePath | null>();
  for (const env of bundle.environments) {
    const paths = (env.descriptor?.files ?? []).map(([path]) => path);
    runnerChanged.set(env.project, firstChanged(comparison, paths));
  }
  for (const startup of bundle.observedStartup) {
    if (runnerChanged.get(startup.project) != null) continue;
    runnerChanged.set(startup.project, firstChanged(comparison, startup.paths));
  }
  return {
    bundle,
    comparison,
    files,
    rules: rulesOf(inputs),
    toRuleChanged: toRules.map((rule) => comparison.anyChanged(rule.matches)),
    runnerChanged,
  };
}

function isListing(path: RelativePath): boolean {
  return path.endsWith("/");
}

function firstChanged(c: Comparison, paths: readonly RelativePath[]): RelativePath | null {
  for (const path of paths) {
    if (isListing(path) ? c.listingChanged(path) : c.fileChanged(path)) return path;
  }
  return null;
}

/**
 * `null` when `p` proves `(project, path)` unchanged at `--to`, else the
 * first reason (D37 item 4) it does not.
 */
export function notKept(
  p: Prover,
  project: ProjectName,
  path: RelativePath,
  toRules: readonly Rule[],
): SelectReason | null {
  const c = p.comparison;
  const entry = p.files.get(fileKey(project, path));
  if (entry === undefined) return c.added(path) ? "new-file" : "missing-from-export";
  if (entry.closure === null || c.fileChanged(path)) return "closure";
  const closure = entry.closure.paths;
  const observed = OBSERVED_MAPS.flatMap((map) => entry.observed[map] ?? []);
  if (closure.some((q) => !isListing(q) && c.fileChanged(q))) return "closure";
  if (observed.some((q) => !isListing(q) && c.fileChanged(q))) return "observed";
  if ([...closure, ...observed].some((q) => isListing(q) && c.listingChanged(q))) return "listing";
  const declared = toRules.some((rule, i) => rule.applies(path) && p.toRuleChanged[i] === true);
  if (declared || appliedLists(p.rules, path) !== appliedLists(toRules, path)) {
    return "declared-input";
  }
  if (p.runnerChanged.get(project) != null) return "runner-file";
  return null;
}
