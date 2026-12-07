import { posix } from "node:path";
import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";
import {
  automatic,
  mechanismsOf,
  pairCoverage,
  type ReachModel,
  ROUTE,
  type TestModel,
} from "./multi-path.js";
import { isModulePath } from "./names.js";
import {
  type BucketFact,
  type CoverageSplit,
  type FileFact,
  type GroupFact,
  type MechanismSplit,
  type ObserverFact,
  type ObserverMode,
  PAIR_COVERAGE,
  ROUTE_MECHANISMS,
  type RouteMechanism,
  type TestFileFact,
} from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): the facts beside the
 * cuts, never advice. Each resolved test group's cost; each mechanism's
 * window seconds and the seconds it alone gave; runtime reads and child
 * loads by observed path or by broad test reader (row 015-128: a test file
 * that re-runs on at least `BROAD_READS` modules outside its imports,
 * setup and declared inputs); each file's and test file's reach.
 */

/** A test file that re-runs on at least this many modules outside its imports, setup and declared inputs reads broadly. */
export const BROAD_READS = 10;

/** Each broad reader's group: `<dir>/*` when its folder holds several of them, else the test file. */
export function broadGroups(readers: Iterable<RelativePath>): ReadonlyMap<RelativePath, string> {
  const byFolder = new Map<string, RelativePath[]>();
  for (const test of new Set(readers)) {
    const folder = posix.dirname(test);
    byFolder.set(folder, [...(byFolder.get(folder) ?? []), test]);
  }
  const out = new Map<RelativePath, string>();
  for (const [folder, tests] of byFolder) {
    for (const test of tests) out.set(test, tests.length > 1 ? `${folder}/*` : test);
  }
  return out;
}

/** The window's re-run seconds: each automatic test file once per edit that re-ran it. */
export function windowSeconds(model: ReachModel): number {
  let total = 0;
  for (const [i, test] of model.tests.entries()) {
    if (automatic(test.file.group.at)) total += test.seconds * (model.testEdits[i]?.length ?? 0);
  }
  return total;
}

const share = (seconds: number, of: number) => (of === 0 ? 0 : seconds / of);

/**
 * Each resolved test group, in `testGroups` order. A manual group's edit
 * seconds are what its known closures would re-run; it adds none to the window.
 */
export function groupFacts(model: ReachModel): GroupFact[] {
  const window = windowSeconds(model);
  return model.snapshot.testGroups.map(({ name, at }) => {
    let testFiles = 0;
    let seconds = 0;
    let editSeconds = 0;
    for (const [i, test] of model.tests.entries()) {
      if (test.file.group.name !== name) continue;
      testFiles++;
      seconds += test.seconds;
      editSeconds += test.seconds * (model.testEdits[i]?.length ?? 0);
    }
    const inSuite = automatic(at);
    return {
      name,
      at,
      inSuite,
      testFiles,
      seconds,
      editSeconds,
      editShare: share(editSeconds, window),
    };
  });
}

const OBSERVED = ROUTE.runtimeRead | ROUTE.childProcess;

/** Module paths the test file re-runs on through runtime reads or child loads only. */
function outsideModules(test: TestModel): number {
  let outside = 0;
  for (const [path, bits] of test.routes) {
    if ((bits & OBSERVED) !== 0 && (bits & ~OBSERVED) === 0 && isModulePath(path)) outside++;
  }
  return outside;
}

type Observers = Map<
  string,
  { mode: ObserverMode; group: string; seconds: number; tests: Set<number> }
>;

function observe(o: Observers, mode: ObserverMode, group: string, index: number, seconds: number) {
  const key = `${mode}\0${group}`;
  const known = o.get(key) ?? { mode, group, seconds: 0, tests: new Set<number>() };
  known.seconds += seconds;
  known.tests.add(index);
  o.set(key, known);
}

/** Each broad reader's group (`<dir>/*` or the test file), of the automatic test files with edits. */
function readerGroups(model: ReachModel): ReadonlyMap<RelativePath, string> {
  return broadGroups(
    model.tests.flatMap((test, i) =>
      automatic(test.file.group.at) &&
      (model.testEdits[i]?.length ?? 0) > 0 &&
      outsideModules(test) >= BROAD_READS
        ? [test.file.ref.path]
        : [],
    ),
  );
}

/** Each mechanism's window seconds, in `ROUTE_MECHANISMS` order, with observer groups for the observed two. */
export function bucketFacts(model: ReachModel, observersLimit = 10): BucketFact[] {
  const window = windowSeconds(model);
  const sum = new Map(ROUTE_MECHANISMS.map((m) => [m, { all: 0, alone: 0 }]));
  const observers = new Map<RouteMechanism, Observers>([
    ["runtimeRead", new Map()],
    ["childProcess", new Map()],
  ]);
  const readers = readerGroups(model);
  for (const [index, test] of model.tests.entries()) {
    if (!automatic(test.file.group.at)) continue;
    const reader = readers.get(test.file.ref.path);
    for (const e of model.testEdits[index] ?? []) {
      const paths = model.kept[e]?.paths ?? [];
      let union = 0;
      for (const path of paths) union |= test.routes.get(path) ?? 0;
      const mechanisms = mechanismsOf(union);
      const alone = mechanisms.length === 1 && !paths.includes(test.file.ref.path);
      for (const m of mechanisms) {
        const s = sum.get(m) as { all: number; alone: number };
        s.all += test.seconds;
        if (alone) s.alone += test.seconds;
        const o = observers.get(m);
        if (o === undefined) continue;
        if (reader !== undefined) {
          observe(o, "broad test reader", reader, index, test.seconds);
          continue;
        }
        const bit = m === "runtimeRead" ? ROUTE.runtimeRead : ROUTE.childProcess;
        for (const path of paths) {
          if (((test.routes.get(path) ?? 0) & bit) !== 0) {
            observe(o, "observed path", path, index, test.seconds);
          }
        }
      }
    }
  }
  return ROUTE_MECHANISMS.map((mechanism): BucketFact => {
    const { all, alone } = sum.get(mechanism) as { all: number; alone: number };
    const o = observers.get(mechanism);
    return {
      mechanism,
      editSeconds: all,
      editShare: share(all, window),
      exclusiveEditSeconds: alone,
      exclusiveEditShare: share(alone, window),
      ...(o === undefined ? {} : { observers: observerFacts(o, window, observersLimit) }),
    };
  });
}

function observerFacts(o: Observers, window: number, limit: number): ObserverFact[] {
  return [...o.values()]
    .sort((a, b) => b.seconds - a.seconds || compare(a.group, b.group))
    .slice(0, limit)
    .map(({ mode, group, seconds, tests }) => ({
      mode,
      group,
      testFiles: tests.size,
      editSeconds: seconds,
      editShare: share(seconds, window),
    }));
}

/** Every source with an automatic test file in its reach, by seconds one edit re-runs. */
export function fileFacts(model: ReachModel): FileFact[] {
  const window = windowSeconds(model);
  const suite = model.tests.reduce((s, t) => s + (automatic(t.file.group.at) ? t.seconds : 0), 0);
  const perEdit = model.kept.map(() => 0);
  for (const [i, test] of model.tests.entries()) {
    if (!automatic(test.file.group.at)) continue;
    for (const e of model.testEdits[i] ?? []) perEdit[e] = (perEdit[e] ?? 0) + test.seconds;
  }
  const facts: FileFact[] = [];
  for (const [path, indexes] of model.byPath) {
    const fact = fileFact(model, path, indexes);
    if (fact.testFiles === 0) continue;
    const edits = model.editsOf.get(path) ?? [];
    const editSeconds = edits.reduce((s, e) => s + (perEdit[e] ?? 0), 0);
    facts.push({
      path,
      ...fact,
      share: share(fact.seconds, suite),
      edits: edits.length,
      editSeconds,
      editShare: share(editSeconds, window),
    });
  }
  return facts.sort((a, b) => b.seconds - a.seconds || compare(a.path, b.path));
}

function fileFact(model: ReachModel, path: RelativePath, indexes: readonly number[]) {
  const mechanisms: MechanismSplit = {};
  const exclusive: MechanismSplit = {};
  const coverage = Object.fromEntries(PAIR_COVERAGE.map((s) => [s, 0])) as CoverageSplit;
  let testFiles = 0;
  let seconds = 0;
  for (const i of indexes) {
    const test = model.tests[i] as TestModel;
    if (!automatic(test.file.group.at)) continue;
    const bits = test.routes.get(path) ?? 0;
    const of = mechanismsOf(bits);
    testFiles++;
    seconds += test.seconds;
    for (const m of of) mechanisms[m] = (mechanisms[m] ?? 0) + test.seconds;
    const [only] = of;
    if (of.length === 1 && only !== undefined) {
      exclusive[only] = (exclusive[only] ?? 0) + test.seconds;
    }
    coverage[pairCoverage(test.file.coverage, path, bits)] += test.seconds;
  }
  return { testFiles, seconds, mechanisms, exclusive, coverage };
}

/** Every test file of an automatic group. */
export function testFileFacts(model: ReachModel): TestFileFact[] {
  return model.tests.flatMap((test, i): TestFileFact[] => {
    if (!automatic(test.file.group.at)) return [];
    const view = test.file.coverage;
    let called: number | null = null;
    if (view.kind === "record") {
      called = 0;
      for (const path of test.routes.keys()) if (view.called.has(path)) called++;
    }
    return [
      {
        project: test.file.ref.project,
        path: test.file.ref.path,
        seconds: test.file.seconds,
        sources: test.routes.size,
        called,
        edits: model.testEdits[i]?.length ?? 0,
        outside: outsideModules(test),
        coverageFresh: test.file.coverageFresh,
      },
    ];
  });
}
