import type { ImportMap } from "../store/import-graph.js";
import type { CheckMoment } from "../types/check-groups.js";
import type { RelativePath } from "../types/common.js";
import type { DeclaredIndex } from "./declared.js";
import { isModulePath } from "./names.js";
import type { CoverageView, ReachEdit } from "./types.js";
import {
  type ImpactSnapshot,
  type ImpactTestFile,
  type PairCoverage,
  ROUTE_MECHANISMS,
  type RouteMechanism,
} from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): per (source, test
 * file) pair, the full set of routes, as bits, never one winner. A test
 * file re-runs on its closure and its project's environment files, and on
 * an edit of itself. `import` is a walked route (cuttable) or the closure
 * of a test file whose walk does not reach the path (Jest, pytest, an
 * incomplete node:test walk), which no import cut removes. A closure path
 * that only the runtime reads is `runtimeRead`.
 */

export const ROUTE = {
  importWalk: 1,
  unwalked: 2,
  setupWalk: 4,
  setupUnwalked: 8,
  declared: 16,
  runtimeRead: 32,
  childProcess: 64,
} as const;

const BITS: Record<RouteMechanism, number> = {
  setup: ROUTE.setupWalk | ROUTE.setupUnwalked,
  declared: ROUTE.declared,
  import: ROUTE.importWalk | ROUTE.unwalked,
  childProcess: ROUTE.childProcess,
  runtimeRead: ROUTE.runtimeRead,
};

/** The mechanisms of a pair's route bits, in `ROUTE_MECHANISMS` order. */
export function mechanismsOf(bits: number): RouteMechanism[] {
  return ROUTE_MECHANISMS.filter((m) => (bits & BITS[m]) !== 0);
}

/** A walk's direct targets by importer, static then dynamic: both load a module. */
export type Adjacency = ReadonlyMap<RelativePath, readonly RelativePath[]>;

const adjacencies = new WeakMap<ImportMap, Adjacency>();

function adjacency(imports: ImportMap): Adjacency {
  let known = adjacencies.get(imports);
  if (known === undefined) {
    known = new Map([...imports].map(([path, t]) => [path, [...t.static, ...t.dynamic]]));
    adjacencies.set(imports, known);
  }
  return known;
}

/** Skips a cut edge; `null` skips none. */
export type CutEdge = ((from: RelativePath, to: RelativePath) => boolean) | null;

/**
 * Breadth first from `starts`; `parents` gets each reached file's parent on
 * a shortest chain. With `until`, it stops once every file of it is reached.
 */
export function reachOf(
  imports: Adjacency,
  starts: readonly RelativePath[],
  cut: CutEdge,
  parents?: Map<RelativePath, RelativePath>,
  until?: ReadonlySet<RelativePath>,
): Set<RelativePath> {
  const seen = new Set<RelativePath>(starts);
  let left = until === undefined ? -1 : [...until].filter((p) => !seen.has(p)).length;
  let frontier = [...starts];
  while (frontier.length > 0 && left !== 0) {
    const next: RelativePath[] = [];
    for (const from of frontier) {
      for (const to of imports.get(from) ?? []) {
        if (seen.has(to) || cut?.(from, to)) continue;
        seen.add(to);
        if (until?.has(to) === true) left--;
        parents?.set(to, from);
        next.push(to);
      }
    }
    frontier = next;
  }
  return seen;
}

/** One listed test file, as the engine reads it. */
export interface TestModel {
  readonly file: ImpactTestFile;
  readonly seconds: number;
  /** Each source it re-runs on and the pair's route bits; never itself or a listing path (`dir/`). */
  readonly routes: ReadonlyMap<RelativePath, number>;
  readonly imports: Adjacency | null;
  readonly environment: {
    readonly roots: readonly RelativePath[];
    readonly imports: Adjacency;
  } | null;
  /** Files its import walk reaches, itself included. */
  readonly importReach: ReadonlySet<RelativePath>;
  /** Files its environment's setup walk reaches from the roots. */
  readonly envReach: ReadonlySet<RelativePath>;
}

/** The model of one snapshot over one list of edits. */
export interface ReachModel {
  readonly snapshot: ImpactSnapshot;
  readonly tests: readonly TestModel[];
  /** Per source path, the indexes of the test files whose routes hold it. */
  readonly byPath: ReadonlyMap<RelativePath, readonly number[]>;
  /** Per path, the indexes of the test files at it. */
  readonly selfOf: ReadonlyMap<RelativePath, readonly number[]>;
  /** The edits, each of the paths this worktree has; an edit of none is left out (015-122). */
  readonly kept: readonly ReachEdit[];
  /** Per path, the indexes in `kept` of the edits that changed it. */
  readonly editsOf: ReadonlyMap<RelativePath, readonly number[]>;
  /** Per test file, the indexes in `kept` of the edits that re-ran it, whatever its group. */
  readonly testEdits: readonly (readonly number[])[];
  /** Per test file, the edited paths among its routes. */
  readonly testEdited: readonly (readonly RelativePath[])[];
}

/** The model over the snapshot's window edits. */
export function buildReachModel(snapshot: ImpactSnapshot): ReachModel {
  const tests = snapshot.testFiles.map((file, index) =>
    testModel(snapshot, file, index, snapshot.declaredIndex),
  );
  const byPath = new Map<RelativePath, number[]>();
  const selfOf = new Map<RelativePath, number[]>();
  for (const [index, test] of tests.entries()) {
    for (const path of test.routes.keys()) push(byPath, path, index);
    push(selfOf, test.file.ref.path, index);
  }
  const kept = snapshot.edits.flatMap((edit) => {
    const paths = [...new Set(edit.paths)].filter((p) => snapshot.modules.hasBytes(p));
    return paths.length === 0 ? [] : [{ at: edit.at, paths }];
  });
  return withEdits({ snapshot, tests, byPath, selfOf }, kept);
}

/** The model over other edits: one edit of each named file, or a named file's window edits. */
export function withEdits(
  model: Pick<ReachModel, "snapshot" | "tests" | "byPath" | "selfOf">,
  kept: readonly ReachEdit[],
): ReachModel {
  const editsOf = new Map<RelativePath, number[]>();
  const testEdits = model.tests.map((): number[] => []);
  for (const [at, edit] of kept.entries()) {
    for (const path of edit.paths) push(editsOf, path, at);
    const rerun = new Set<number>();
    for (const path of edit.paths) {
      for (const index of model.byPath.get(path) ?? []) rerun.add(index);
      for (const index of model.selfOf.get(path) ?? []) rerun.add(index);
    }
    for (const index of rerun) testEdits[index]?.push(at);
  }
  const testEdited = model.tests.map((test) =>
    [...test.routes.keys()].filter((path) => editsOf.has(path)),
  );
  return { ...model, kept, editsOf, testEdits, testEdited };
}

function push<K, V>(map: Map<K, V[]>, key: K, value: V) {
  const known = map.get(key);
  if (known === undefined) map.set(key, [value]);
  else known.push(value);
}

function testModel(
  snapshot: ImpactSnapshot,
  file: ImpactTestFile,
  index: number,
  declared: DeclaredIndex,
): TestModel {
  const walked = file.closure === null ? undefined : snapshot.graph?.walk(file.ref);
  const imports = walked === undefined ? null : adjacency(walked.imports);
  const env = walked?.environment;
  const environment =
    env === undefined ? null : { roots: env.roots, imports: adjacency(env.imports) };
  const importReach =
    imports === null ? new Set<RelativePath>() : reachOf(imports, [file.ref.path], null);
  const envReach =
    environment === null
      ? new Set<RelativePath>()
      : reachOf(environment.imports, environment.roots, null);
  const envFiles = new Set(env?.files ?? []);
  const routes = new Map<RelativePath, number>();
  const bitsOf = (path: RelativePath) =>
    routeBits(path, {
      file,
      index,
      declared,
      walked: imports !== null,
      importReach,
      envReach,
      envFiles,
    });
  for (const path of file.closure === null ? [] : [...file.closure, ...envFiles]) {
    if (path === file.ref.path || path.endsWith("/") || routes.has(path)) continue;
    routes.set(path, bitsOf(path));
  }
  return { file, seconds: file.seconds ?? 0, routes, imports, environment, importReach, envReach };
}

function routeBits(
  path: RelativePath,
  of: {
    readonly file: ImpactTestFile;
    readonly index: number;
    readonly declared: DeclaredIndex;
    /** The test file has an import walk; without one, a closure module may be an import too. */
    readonly walked: boolean;
    readonly importReach: ReadonlySet<RelativePath>;
    readonly envReach: ReadonlySet<RelativePath>;
    readonly envFiles: ReadonlySet<RelativePath>;
  },
): number {
  let bits = 0;
  if (of.importReach.has(path)) bits |= ROUTE.importWalk;
  if (of.envFiles.has(path)) bits |= of.envReach.has(path) ? ROUTE.setupWalk : ROUTE.setupUnwalked;
  if (of.declared.patternsFor(of.index, path).length > 0) bits |= ROUTE.declared;
  if (of.file.runtimeRead.has(path)) bits |= ROUTE.runtimeRead;
  if (of.file.childProcess.has(path)) bits |= ROUTE.childProcess;
  // Row 015-135: with no walk, nothing shows a declared module is not imported too, so no cut drops it.
  if (!of.walked && (bits & ROUTE.declared) !== 0 && isModulePath(path)) bits |= ROUTE.unwalked;
  if (bits === 0) bits = isModulePath(path) ? ROUTE.unwalked : ROUTE.runtimeRead;
  return bits;
}

/** The mechanisms of the pair (`path`, test file at `index`); empty when it does not re-run on it. */
export function pairMechanisms(
  model: ReachModel,
  index: number,
  path: RelativePath,
): RouteMechanism[] {
  return mechanismsOf(model.tests[index]?.routes.get(path) ?? 0);
}

/**
 * D11's coverage of one pair, strongest first: a test file's own edit
 * reads `called`. A source the record cannot confirm reads `unknown`; one
 * it does not hold reads `notLoaded` on an import route, else `outside`.
 */
export function pairCoverage(view: CoverageView, path: RelativePath, bits: number): PairCoverage {
  if (view.kind === "unknown") return "unknown";
  if (view.kind === "none") return "noRecord";
  if (view.called.has(path)) return "called";
  if (view.loaded.has(path)) return "loadedOnly";
  if (view.unread.has(path)) return "unknown";
  return (bits & BITS.import) !== 0 ? "notLoaded" : "outside";
}

/** Whether a moment runs on edits at all, and at the edit itself. */
export const automatic = (at: CheckMoment) => at !== "manual";
export const atEdit = (at: CheckMoment) => at === "edit";
