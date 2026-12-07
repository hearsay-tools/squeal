import { compare } from "../fs/compare.js";
import type { CheckMoment } from "../types/check-groups.js";
import type { RelativePath } from "../types/common.js";
import type { DeclaredIndex } from "./declared.js";
import {
  atEdit,
  automatic,
  type CutEdge,
  pairCoverage,
  type ReachModel,
  ROUTE,
  reachOf,
  type TestModel,
} from "./multi-path.js";
import {
  type CoverageSplit,
  type CutSpec,
  type ImportCut,
  PAIR_COVERAGE,
  type PairCoverage,
  type SimulatedFile,
  type SimulationResult,
} from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): exact counterfactual
 * cuts. Import cuts skip edges in every test and setup walk, `--without-
 * input` drops declared rules, `--group` moves groups; all apply together.
 * A test file leaves a source's reach only when no route of the pair is
 * left, and an edit of the test file itself always re-runs it.
 */

const zeroSplit = (): Record<PairCoverage, number> =>
  Object.fromEntries(PAIR_COVERAGE.map((s) => [s, 0])) as CoverageSplit;

function cutEdge(cuts: readonly ImportCut[]): CutEdge {
  if (cuts.length === 0) return null;
  const nodes = new Set<RelativePath>();
  const edges = new Map<RelativePath, Set<RelativePath>>();
  for (const { from, to } of cuts) {
    if (to === null) nodes.add(from);
    else edges.set(from, (edges.get(from) ?? new Set()).add(to));
  }
  // Called on every edge a walk visits again: two set reads, no string built.
  return (from, to) => nodes.has(from) || edges.get(from)?.has(to) === true;
}

/** Each test file's moment under `--group`; an unknown group name is an error. */
function momentOf(model: ReachModel, spec: CutSpec): (test: TestModel) => CheckMoment {
  const known = new Set(model.snapshot.testGroups.map((g) => g.name));
  const moved = new Map<string, CheckMoment>();
  for (const group of spec.groups) {
    if (!known.has(group.name)) throw new Error(`squeal impact: no test group named ${group.name}`);
    moved.set(group.name, group.at);
  }
  return (test) => moved.get(test.file.group.name) ?? test.file.group.at;
}

/** The routes a cut can remove; a pair with any other route stays. */
const CUTTABLE = ROUTE.importWalk | ROUTE.setupWalk | ROUTE.declared;
const NONE: ReadonlySet<RelativePath> = new Set();

const cuttables = new WeakMap<ReachModel, (readonly RelativePath[] | undefined)[]>();

/** The edited paths of the test file at `index` whose every route a cut can remove, read once per model. */
function cuttableEdited(model: ReachModel, index: number): readonly RelativePath[] {
  let known = cuttables.get(model);
  if (known === undefined) {
    known = [];
    cuttables.set(model, known);
  }
  let paths = known[index];
  if (paths === undefined) {
    const routes = (model.tests[index] as TestModel).routes;
    paths = (model.testEdited[index] ?? []).filter((p) => ((routes.get(p) ?? 0) & ~CUTTABLE) === 0);
    known[index] = paths;
  }
  return paths;
}

const touches = (froms: ReadonlySet<RelativePath>, reach: ReadonlySet<RelativePath>) => {
  for (const from of froms) if (reach.has(from)) return true;
  return false;
};

/** The edited paths of the test file at `index` that the cut leaves with no route. */
function droppedPaths(
  model: ReachModel,
  index: number,
  cut: { edge: CutEdge; froms: ReadonlySet<RelativePath>; declared: DeclaredIndex | null },
): ReadonlySet<RelativePath> {
  const test = model.tests[index] as TestModel;
  // Each walk again only while a cut node is on it, and only until it finds every edited path.
  const walkImports =
    cut.edge !== null && test.imports !== null && touches(cut.froms, test.importReach);
  const walkSetup =
    cut.edge !== null && test.environment !== null && touches(cut.froms, test.envReach);
  if (!walkImports && !walkSetup && cut.declared === null) return NONE;
  const edited = cuttableEdited(model, index);
  if (edited.length === 0) return NONE;
  const bitsOf = (path: RelativePath) => test.routes.get(path) ?? 0;
  const wanted = (bit: number) => new Set(edited.filter((p) => (bitsOf(p) & bit) !== 0));
  const imports =
    walkImports && test.imports !== null
      ? reachOf(test.imports, [test.file.ref.path], cut.edge, undefined, wanted(ROUTE.importWalk))
      : test.importReach;
  const env = test.environment;
  const setup =
    walkSetup && env !== null
      ? reachOf(env.imports, env.roots, cut.edge, undefined, wanted(ROUTE.setupWalk))
      : test.envReach;
  const gone = new Set<RelativePath>();
  for (const path of edited) {
    let bits = test.routes.get(path) ?? 0;
    if (!imports.has(path)) bits &= ~ROUTE.importWalk;
    if (!setup.has(path)) bits &= ~ROUTE.setupWalk;
    if (cut.declared?.patternsFor(index, path).length === 0) bits &= ~ROUTE.declared;
    if (bits === 0) gone.add(path);
  }
  return gone;
}

/** The strongest coverage state of the pairs an edit drops; an edit of the test file itself reads `called`. */
function strongest(test: TestModel, paths: readonly RelativePath[]): PairCoverage {
  let best = PAIR_COVERAGE.length - 1;
  for (const path of paths) {
    const state =
      path === test.file.ref.path
        ? "called"
        : pairCoverage(test.file.coverage, path, test.routes.get(path) ?? 0);
    best = Math.min(best, PAIR_COVERAGE.indexOf(state));
  }
  return PAIR_COVERAGE[best] as PairCoverage;
}

interface Tally {
  window: number;
  editMoment: number;
}

const add = (tally: Tally, at: CheckMoment, seconds: number) => {
  if (automatic(at)) tally.window += seconds;
  if (atEdit(at)) tally.editMoment += seconds;
};

const bases = new WeakMap<ReachModel, Tally>();

/** The window's totals at each test file's own moment, read once per model. */
function baseTotals(model: ReachModel): Tally {
  let base = bases.get(model);
  if (base === undefined) {
    const tally = { window: 0, editMoment: 0 };
    for (const [i, test] of model.tests.entries()) {
      add(tally, test.file.group.at, test.seconds * (model.testEdits[i]?.length ?? 0));
    }
    base = tally;
    bases.set(model, base);
  }
  return base;
}

interface Simulation {
  readonly before: Readonly<Tally>;
  readonly after: Tally;
  readonly byCoverage: { windowSeconds: CoverageSplit; editMomentSeconds: CoverageSplit };
  readonly files: Map<RelativePath, { seconds: number; tests: Set<number> }>;
}

/**
 * One test file's edits after the cut, as changes to `after` (which starts
 * at the window's totals): its moment `at` now, `gone` its dropped paths.
 * Whether it saved any.
 */
function simulateTest(
  model: ReachModel,
  index: number,
  at: CheckMoment,
  gone: ReadonlySet<RelativePath>,
  sim: Simulation,
): boolean {
  const test = model.tests[index] as TestModel;
  const self = test.file.ref.path;
  const was = test.file.group.at;
  let saved = false;
  for (const e of model.testEdits[index] ?? []) {
    const paths = model.kept[e]?.paths ?? [];
    const lost =
      gone.size > 0 && !paths.some((p) => p === self || (test.routes.has(p) && !gone.has(p)));
    add(sim.after, was, -test.seconds);
    if (!lost) add(sim.after, at, test.seconds);
    const window = automatic(was) && (lost || !automatic(at));
    const editMoment = atEdit(was) && (lost || !atEdit(at));
    if (!window && !editMoment) continue;
    saved = true;
    const pairs = paths.filter((p) => (lost ? gone.has(p) : p === self || test.routes.has(p)));
    const state = strongest(test, pairs);
    if (editMoment) sim.byCoverage.editMomentSeconds[state] += test.seconds;
    if (!window) continue;
    sim.byCoverage.windowSeconds[state] += test.seconds;
    for (const path of pairs) {
      const file = sim.files.get(path) ?? { seconds: 0, tests: new Set<number>() };
      file.seconds += test.seconds;
      file.tests.add(index);
      sim.files.set(path, file);
    }
  }
  return saved;
}

/** Every flag of `spec` applied together, against the model's window. */
export function simulateCuts(model: ReachModel, spec: CutSpec, topFiles = 10): SimulationResult {
  const now = momentOf(model, spec);
  const cut = {
    edge: cutEdge(spec.cuts),
    froms: new Set(spec.cuts.map((c) => c.from)),
    declared:
      spec.withoutInputs.length === 0
        ? null
        : model.snapshot.declaredIndex.withoutPatterns(spec.withoutInputs),
  };
  const base = baseTotals(model);
  const sim: Simulation = {
    before: base,
    after: { ...base },
    byCoverage: { windowSeconds: zeroSplit(), editMomentSeconds: zeroSplit() },
    files: new Map(),
  };
  let testFiles = 0;
  for (const [index, test] of model.tests.entries()) {
    if ((model.testEdits[index] ?? []).length === 0) continue;
    const at = now(test);
    const gone = droppedPaths(model, index, cut);
    // A test file the flags leave alone re-runs on the same edits at the same moment.
    if (gone.size === 0 && at === test.file.group.at) continue;
    if (simulateTest(model, index, at, gone, sim)) testFiles++;
  }
  const { before, after } = sim;
  const totals = (t: Tally) => ({ windowSeconds: t.window, editMomentSeconds: t.editMoment });
  return {
    spec,
    before: totals(before),
    after: totals(after),
    saved: {
      windowSeconds: before.window - after.window,
      editMomentSeconds: before.editMoment - after.editMoment,
    },
    byCoverage: sim.byCoverage,
    testFiles,
    topFiles: [...sim.files]
      .map(
        ([path, f]): SimulatedFile => ({
          path,
          savedEditSeconds: f.seconds,
          testFiles: f.tests.size,
        }),
      )
      .sort((a, b) => b.savedEditSeconds - a.savedEditSeconds || compare(a.path, b.path))
      .slice(0, topFiles),
  };
}
