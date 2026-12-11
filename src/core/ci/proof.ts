import { declaredInputMatcher } from "../keys/closure.js";
import { createInputMatcher } from "../keys/glob.js";
import { listedDirectory } from "../keys/observed.js";
import { OBSERVED_MAPS, type ResultsBundle } from "../store/transfer-bundle.js";
import type { RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";

/*
 * Spec 018 D41: `squeal ci proof`, the pure part. Which differing paths an
 * ignore list leaves out, which paths no ignore can leave out (the guard),
 * and the verdict over the `--against` commits in order. Git and the
 * command line are `proof-git.ts` and `src/cli/ci-proof.ts`.
 */

export const PROOF_FORMAT = "squeal-ci-proof/1";

/** The policy file: always guarded, since it holds `inputs` and the ignore list. */
export const CONFIG_FILE = "squeal.config.json";

/** How many differing paths `treeDiffPaths` holds at most; `diffCount` counts all. */
export const SHOWN_PATHS = 100;

type Matcher = (path: RelativePath) => boolean;

/**
 * D41: ignored iff the config's ordered list or the `--ignore` list ignores
 * it, each evaluated on its own with D35's `!` (a union, so a `--ignore`
 * glob cannot undo the config's `!`, nor the reverse).
 */
export function ignoreMatcher(lists: readonly (readonly string[])[]): Matcher {
  const matchers = lists.filter((list) => list.length > 0).map(createInputMatcher);
  return (path) => matchers.some((matches) => matches(path));
}

/** The paths an export says tests read: files, and the directories they listed. */
export interface ExportGuard {
  readonly files: ReadonlySet<RelativePath>;
  /** Listed directories without their slash; `""` is the root. */
  readonly directories: readonly RelativePath[];
}

/**
 * D41: every path of each test file's closure and observed maps, each
 * project's start-up paths and descriptor files; a listing path (`dir/`)
 * as a directory.
 */
export function exportGuard(bundles: readonly ResultsBundle[]): ExportGuard {
  const files = new Set<RelativePath>();
  const directories = new Set<RelativePath>();
  const add = (path: RelativePath) => {
    const listed = listedDirectory(path);
    if (listed === null) files.add(path);
    else directories.add(listed);
  };
  for (const bundle of bundles) {
    for (const file of bundle.testFiles) {
      add(file.path);
      for (const path of file.closure?.paths ?? []) add(path);
      for (const map of OBSERVED_MAPS) for (const path of file.observed[map] ?? []) add(path);
    }
    for (const startup of bundle.observedStartup) for (const path of startup.paths) add(path);
    for (const environment of bundle.environments) {
      for (const [path] of environment.descriptor?.files ?? []) add(path);
    }
  }
  return { files, directories: [...directories] };
}

/** What guards one comparison: the `inputs` at both commits and the exports. */
export interface Guard {
  /** `inputs` at `--head` and at the `--against` commit. */
  readonly inputs: readonly PolicyInputs[];
  /** `null`: no export covers this comparison, so the guard is `inputs-only`. */
  readonly exported: ExportGuard | null;
}

/** The predicate of paths no ignore glob may leave out. */
export function guardMatcher(guard: Guard): Matcher {
  const declared = guard.inputs.map(declaredInputMatcher);
  // A map's test-file globs too: a test file is read by its own run.
  const tests = guard.inputs.flatMap((inputs) =>
    Array.isArray(inputs) ? [] : [createInputMatcher(Object.keys(inputs))],
  );
  const { files, directories } = guard.exported ?? { files: new Set(), directories: [] };
  return (path) =>
    path === CONFIG_FILE ||
    declared.some((matches) => matches(path)) ||
    tests.some((matches) => matches(path)) ||
    files.has(path) ||
    directories.some((dir) => dir === "" || path.startsWith(`${dir}/`));
}

/** One differing path list judged: what stays and what the ignore list left out. */
export interface Judged {
  readonly remaining: readonly RelativePath[];
  readonly ignored: readonly RelativePath[];
}

/** D41: a differing path is left out when ignored and not guarded. */
export function judge(diff: readonly RelativePath[], ignored: Matcher, guarded: Matcher): Judged {
  const remaining: RelativePath[] = [];
  const left: RelativePath[] = [];
  for (const path of diff) {
    if (ignored(path) && !guarded(path)) left.push(path);
    else remaining.push(path);
  }
  return { remaining, ignored: left };
}

export type GuardCoverage = "inputs+export" | "inputs-only";

/** One `--against` commit as `ci proof` found it. */
export type Candidate =
  | {
      readonly against: string;
      readonly status: "compared";
      readonly commit: string;
      readonly judged: Judged;
      readonly guardCoverage: GuardCoverage;
    }
  | {
      readonly against: string;
      readonly status: "unavailable" | "refused";
      readonly reason: string;
    };

/** One candidate in the `--json` output. */
export interface CandidateReport {
  readonly against: string;
  readonly commit: string | null;
  readonly status: "proven" | "differs" | "unavailable" | "refused";
  readonly diffCount: number | null;
  readonly reason?: string;
}

/** `squeal-ci-proof/1`, what `--json` prints. */
export interface ProofReport {
  readonly format: typeof PROOF_FORMAT;
  readonly proven: boolean;
  readonly head: string | null;
  /** The first `--against` commit proven; `null` when none is. */
  readonly matchedCommit: string | null;
  /** The commit `ignoredChangedPaths` and `treeDiffPaths` are against: the matched or the closest. */
  readonly comparedCommit: string | null;
  /** `null` when no commit was compared. */
  readonly guardCoverage: GuardCoverage | null;
  readonly ignoredChangedPaths: readonly RelativePath[];
  /** The paths that still differ, at most `SHOWN_PATHS`; `[]` when proven. */
  readonly treeDiffPaths: readonly RelativePath[];
  /** How many paths still differ against `comparedCommit`; `0` when proven or nothing was compared. */
  readonly diffCount: number;
  readonly candidates: readonly CandidateReport[];
  readonly warnings: readonly string[];
}

/**
 * D41: proven by the first compared candidate in `--against` order with no
 * remaining path; else not proven, with the closest compared candidate's
 * paths (fewest remaining, the earlier on a tie).
 */
export function verdict(
  head: string | null,
  candidates: readonly Candidate[],
  warnings: readonly string[],
): ProofReport {
  const compared = candidates.filter((c) => c.status === "compared");
  const matched = compared.find((c) => c.judged.remaining.length === 0) ?? null;
  const closest =
    matched ??
    compared.reduce<(typeof compared)[number] | null>(
      (best, c) =>
        best === null || c.judged.remaining.length < best.judged.remaining.length ? c : best,
      null,
    );
  const reports = candidates.map((c): CandidateReport => {
    if (c.status !== "compared") {
      return {
        against: c.against,
        commit: null,
        status: c.status,
        diffCount: null,
        reason: c.reason,
      };
    }
    const diffCount = c.judged.remaining.length;
    const status = diffCount === 0 ? "proven" : "differs";
    return { against: c.against, commit: c.commit, status, diffCount };
  });
  const coverage = closest?.guardCoverage ?? null;
  const allWarnings =
    coverage === "inputs-only"
      ? [
          ...warnings,
          "no export for the compared commit: the guard covers declared inputs only; re-include with ! in ci.proof.ignore any path tests read outside inputs",
        ]
      : warnings;
  const remaining = matched === null ? (closest?.judged.remaining ?? []) : [];
  return {
    format: PROOF_FORMAT,
    proven: matched !== null,
    head,
    matchedCommit: matched?.commit ?? null,
    comparedCommit: closest?.commit ?? null,
    guardCoverage: coverage,
    ignoredChangedPaths: closest?.judged.ignored ?? [],
    treeDiffPaths: remaining.slice(0, SHOWN_PATHS),
    diffCount: remaining.length,
    candidates: reports,
    warnings: allWarnings,
  };
}

/** D41: the `$GITHUB_OUTPUT` lines. */
export function githubOutput(report: ProofReport): string {
  return [
    `proven=${report.proven}`,
    `matched_commit=${report.matchedCommit ?? ""}`,
    `diff_count=${report.diffCount}`,
    "",
  ].join("\n");
}
