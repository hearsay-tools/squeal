import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";
import { simulateCuts } from "./cuts.js";
import {
  type Adjacency,
  automatic,
  type ReachModel,
  ROUTE,
  reachOf,
  type TestModel,
  withEdits,
} from "./multi-path.js";
import { type CandidateCut, type CandidateKind, type CutSpec, NO_CUT } from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): exact candidate cuts.
 * Import edges and nodes on the shortest chains to the edited files, and
 * the declared input globs that fire on them, are ordered by the
 * pair-seconds through them; the best of each kind are then scored by an
 * exact lone `simulateCuts`, so the work stays bounded.
 */

export interface RankOptions {
  /** Import edges, import nodes and declared input globs scored exactly; the rest are not. */
  readonly edges?: number;
  readonly nodes?: number;
  readonly inputs?: number;
  /** With no edits, the top reach files each scored as one edit. */
  readonly topReach?: number;
}

const KIND_ORDER: readonly CandidateKind[] = ["import-edge", "import-node", "declared-input"];

/**
 * Candidate cuts, each scored by an exact lone simulation, best first;
 * those that save nothing are left out. Candidates come from the shortest
 * chains to the edited files (or, with no edits, to the top reach files)
 * and the declared inputs that fire on them, so the work stays bounded.
 */
export function rankCandidateCuts(model: ReachModel, options: RankOptions = {}): CandidateCut[] {
  const { edges = 20, nodes = 10, inputs = 10, topReach = 50 } = options;
  const pseudo = model.kept.length === 0;
  const scoring = pseudo ? withEdits(model, topReachEdits(model, topReach)) : model;
  if (scoring.kept.length === 0) return [];
  const window = simulateCuts(model, NO_CUT).before.windowSeconds;
  const weights = chainWeights(scoring);
  const best = (map: Map<string, number>, n: number) =>
    [...map]
      .sort((a, b) => b[1] - a[1] || compare(a[0], b[0]))
      .slice(0, n)
      .map(([key]) => key);
  const candidates: {
    kind: CandidateKind;
    from: string;
    to: RelativePath | null;
    spec: CutSpec;
    extra: Partial<CandidateCut>;
  }[] = [
    ...best(weights.edges, edges).map((key) => {
      const [from, to] = key.split("\0") as [RelativePath, RelativePath];
      return {
        kind: "import-edge" as const,
        from,
        to,
        spec: { ...NO_CUT, cuts: [{ from, to }] },
        extra: {},
      };
    }),
    ...best(weights.nodes, nodes).map((from) => ({
      kind: "import-node" as const,
      from,
      to: null,
      spec: { ...NO_CUT, cuts: [{ from, to: null }] },
      extra: { barrel: scoring.snapshot.modules.barrel(from) },
    })),
    ...firingInputs(scoring, inputs).map(({ input, tests }) => ({
      kind: "declared-input" as const,
      from: input,
      to: null,
      spec: { ...NO_CUT, withoutInputs: [input] },
      extra: { tests },
    })),
  ];
  const scored = candidates.flatMap(({ kind, from, to, spec, extra }): CandidateCut[] => {
    const result = simulateCuts(scoring, spec, 0);
    const saved = result.saved.windowSeconds;
    if (saved <= 0) return [];
    return [
      {
        kind,
        from,
        to,
        ...extra,
        savedEditSeconds: pseudo ? 0 : saved,
        savedEditShare: pseudo || window === 0 ? 0 : saved / window,
        savedPerEditSeconds: saved / scoring.kept.length,
        testFiles: result.testFiles,
        byCoverage: result.byCoverage.windowSeconds,
      },
    ];
  });
  return scored.sort(
    (a, b) =>
      b.savedPerEditSeconds - a.savedPerEditSeconds ||
      KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind) ||
      compare(a.from, b.from) ||
      compare(a.to ?? "", b.to ?? ""),
  );
}

/** One edit of each of the `n` files whose automatic reach holds the most seconds. */
function topReachEdits(model: ReachModel, n: number) {
  const seconds = [...model.byPath]
    .filter(([path]) => model.snapshot.modules.hasBytes(path))
    .map(([path, indexes]) => {
      let sum = 0;
      for (const i of indexes) {
        const test = model.tests[i] as TestModel;
        if (automatic(test.file.group.at)) sum += test.seconds;
      }
      return [path, sum] as const;
    })
    .filter(([, sum]) => sum > 0)
    .sort((a, b) => b[1] - a[1] || compare(a[0], b[0]));
  return seconds.slice(0, n).map(([path], at) => ({ at, paths: [path] }));
}

/**
 * Pair-seconds through each edge and node of the shortest chains from the
 * automatic test files, and from their setup roots, to their edited files:
 * only the order of candidates, never a saving.
 */
function chainWeights(model: ReachModel) {
  const edges = new Map<RelativePath, Map<RelativePath, number>>();
  const nodes = new Map<string, number>();
  const credit = (
    parents: ReadonlyMap<RelativePath, RelativePath>,
    path: RelativePath,
    w: number,
  ) => {
    for (
      let child = path, parent = parents.get(child);
      parent !== undefined;
      parent = parents.get(child)
    ) {
      const targets = edges.get(parent) ?? new Map<RelativePath, number>();
      targets.set(child, (targets.get(child) ?? 0) + w);
      edges.set(parent, targets);
      if (!model.selfOf.has(parent)) nodes.set(parent, (nodes.get(parent) ?? 0) + w);
      child = parent;
    }
  };
  const setupParents = new WeakMap<Adjacency, Map<RelativePath, RelativePath>>();
  for (const [index, test] of model.tests.entries()) {
    const edited = model.testEdited[index] ?? [];
    if (edited.length === 0 || !automatic(test.file.group.at)) continue;
    let own: Map<RelativePath, RelativePath> | undefined;
    const env = test.environment;
    for (const path of edited) {
      const bits = test.routes.get(path) ?? 0;
      const w = test.seconds * (model.editsOf.get(path)?.length ?? 0);
      if ((bits & ROUTE.importWalk) !== 0 && test.imports !== null) {
        if (own === undefined) {
          own = new Map();
          reachOf(test.imports, [test.file.ref.path], null, own);
        }
        credit(own, path, w);
      }
      if ((bits & ROUTE.setupWalk) !== 0 && env !== null) {
        let parents = setupParents.get(env.imports);
        if (parents === undefined) {
          parents = new Map();
          reachOf(env.imports, env.roots, null, parents);
          setupParents.set(env.imports, parents);
        }
        credit(parents, path, w);
      }
    }
  }
  // Keyed once per edge, after the credits, which run once per pair and chain link.
  const flat = new Map<string, number>();
  for (const [from, targets] of edges) for (const [to, w] of targets) flat.set(`${from}\0${to}`, w);
  return { edges: flat, nodes };
}

/** Declared input globs that give an edited file to a test file, by the seconds they fire on. */
function firingInputs(model: ReachModel, n: number) {
  const fired = new Map<string, { seconds: number; tests: Set<string | null> }>();
  for (const rule of model.snapshot.declaredIndex.rules) {
    let seconds = 0;
    for (const path of rule.paths) {
      const edits = model.editsOf.get(path)?.length ?? 0;
      if (edits === 0) continue;
      for (const i of model.byPath.get(path) ?? []) {
        if (rule.testIndexes.has(i)) seconds += (model.tests[i]?.seconds ?? 0) * edits;
      }
    }
    if (seconds === 0) continue;
    const known = fired.get(rule.input) ?? { seconds: 0, tests: new Set<string | null>() };
    known.seconds += seconds;
    known.tests.add(rule.tests);
    fired.set(rule.input, known);
  }
  return [...fired]
    .sort((a, b) => b[1].seconds - a[1].seconds || compare(a[0], b[0]))
    .slice(0, n)
    .map(([input, { tests }]) => ({ input, tests: [...tests] }));
}
