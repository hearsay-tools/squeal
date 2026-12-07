import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";
import {
  automatic,
  mechanismsOf,
  pairCoverage,
  type ReachModel,
  type TestModel,
  withEdits,
} from "./multi-path.js";
import { rankCandidateCuts } from "./rank.js";
import { type CandidateCut, type FileFact, type NamedFileFact, PAIR_COVERAGE } from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-135): the named files in
 * full. Each gives its reach facts, every route mechanism of each of its
 * test files, and the best exact cuts of its own edits. `--limit` bounds
 * its test files (015-116, P10: one file of cezar's sequencer re-ran 1,568)
 * and `--offset` skips the first of them (row 015-129).
 */

/** Whether a path is one of `paths` or under one; `""` names the whole worktree. */
export const named = (paths: readonly RelativePath[]) => (path: RelativePath) =>
  paths.some((p) => p === "" || path === p || path.startsWith(`${p}/`));

/**
 * Row 015-129: `[offset, offset + limit)` of `items` and how many follow it;
 * past the end, an empty page and none more. `limit` may be infinite.
 */
export function page<T>(items: readonly T[], offset: number, limit: number): [T[], number] {
  const shown = items.slice(offset, offset + limit);
  return [shown, Math.max(0, items.length - offset - shown.length)];
}

/** Cuts a named file lists, and the candidates of each kind scored for it. */
const NAMED_CUTS = 3;
const NAMED_RANK = { edges: 5, nodes: 5, inputs: 3 } as const;

export interface NamedOptions {
  readonly limit: number;
  readonly offset: number;
  /** The window's re-run seconds, the base of each cut's share. */
  readonly window: number;
}

/** The named files with reach, by path, then each named path no test file re-runs on. */
export function namedFiles(
  model: ReachModel,
  facts: readonly FileFact[],
  paths: readonly RelativePath[],
  options: NamedOptions,
): NamedFileFact[] {
  const isNamed = named(paths);
  const exact = new Set(paths);
  const files = facts
    // Row 015-138 (finding 3): folder matches keep only files present in this worktree; exact names stay.
    .filter(
      (f) => isNamed(f.path) && (exact.has(f.path) || model.snapshot.modules.hasBytes(f.path)),
    )
    .sort((a, b) => compare(a.path, b.path));
  const absent = paths.filter((p) => !files.some((f) => named([p])(f.path)));
  return [
    ...files.map((fact) => namedFact(model, fact, options)),
    ...absent.map((path) => emptyFact(model, path)),
  ];
}

function namedFact(model: ReachModel, fact: FileFact, options: NamedOptions): NamedFileFact {
  const tests = (model.byPath.get(fact.path) ?? [])
    .map((i) => model.tests[i] as TestModel)
    .filter((test) => automatic(test.file.group.at))
    .map((test) => {
      const bits = test.routes.get(fact.path) ?? 0;
      return {
        project: test.file.ref.project,
        path: test.file.ref.path,
        seconds: test.file.seconds,
        mechanisms: mechanismsOf(bits),
        coverage: pairCoverage(test.file.coverage, fact.path, bits),
      };
    })
    .sort((a, b) => (b.seconds ?? 0) - (a.seconds ?? 0) || compare(a.path, b.path));
  const [shown, moreTests] = page(tests, options.offset, options.limit);
  return { ...fact, cuts: pathCuts(model, fact.path, options.window), tests: shown, moreTests };
}

/**
 * The best exact cuts of `path`'s own edits in the window; with none, of
 * one edit of it, which saves no window seconds, only seconds per edit.
 */
function pathCuts(model: ReachModel, path: RelativePath, window: number): CandidateCut[] {
  const own = (model.editsOf.get(path) ?? []).flatMap((e) => model.kept[e] ?? []);
  const none = own.length === 0;
  const scoring = withEdits(model, none ? [{ at: 0, paths: [path] }] : own);
  return rankCandidateCuts(scoring, NAMED_RANK)
    .slice(0, NAMED_CUTS)
    .map((cut) => ({
      ...cut,
      savedEditSeconds: none ? 0 : cut.savedEditSeconds,
      savedEditShare: none || window === 0 ? 0 : cut.savedEditSeconds / window,
    }));
}

function emptyFact(model: ReachModel, path: RelativePath): NamedFileFact {
  const zero = Object.fromEntries(PAIR_COVERAGE.map((s) => [s, 0])) as FileFact["coverage"];
  return {
    path,
    testFiles: 0,
    seconds: 0,
    share: 0,
    edits: model.editsOf.get(path)?.length ?? 0,
    editSeconds: 0,
    editShare: 0,
    mechanisms: {},
    exclusive: {},
    coverage: zero,
    cuts: [],
    tests: [],
    moreTests: 0,
  };
}
