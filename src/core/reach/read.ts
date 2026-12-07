import { coverageOn } from "../code/coverage/runtime.js";
import type { CodeStore } from "../code/store/types.js";
import { readPolicy } from "../daemon/policy.js";
import { closureFor } from "../delivery/closure.js";
import { compare } from "../fs/compare.js";
import { worktreeIdFor } from "../fs/git-layout.js";
import { ObservedSets } from "../keys/observed.js";
import { durationOf } from "../scheduler/files.js";
import { groupView } from "../scheduler/slow.js";
import { hasImportGraphTables } from "../store/import-edges.js";
import { type ImportGraph, readImportGraph, type TestWalk } from "../store/import-graph.js";
import { readEdits } from "../store/repos/edits.js";
import { connectionOf } from "../store/store.js";
import type { FunctionCount } from "../types/code.js";
import type { RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import { kindOfProject, RUNNER_KINDS } from "../types/runner-kinds.js";
import type { Store } from "../types/store.js";
import { buildDeclaredIndex, type DeclaredIndex } from "./declared.js";
import { moduleFacts } from "./modules.js";
import { staleReader } from "./stale.js";
import { readStaleCoverage } from "./stale-coverage.js";
import type { ReachTestFile } from "./types.js";
import type { ImpactSnapshot, ImpactTestFile, TestGroup } from "./v3-types.js";

/*
 * Spec 015 D11: the snapshot `squeal impact` analyses, read from one read
 * transaction of each store. It runs no test and writes nothing: result
 * reads pass `usedAt` 0, and the observed maps are read, never merged. A
 * test file with no closure or walk at its current key reads its newest
 * stored ones (row 015-128, `stale.ts`), and one with no coverage record
 * at its current key the newest stored record (row 015-134,
 * `stale-coverage.ts`); the snapshot counts both. As amended 2026-12-07
 * (row 015-135), a manual group's test files read their exact closures,
 * so `--group` can move them, and take the stale fallback only when
 * `--group` moves their group to a moment that runs.
 */

export interface SnapshotSource {
  readonly store: Store;
  readonly root: string;
  /** The code store as `openExistingCodeStore` opens it; `null` when it does not exist. */
  readonly code: CodeStore | null;
  /** Manual groups `--group` moves to a moment that runs. */
  readonly promotedGroups?: ReadonlySet<string>;
}

/** The resolved test groups of `policy`, in its order, and the names of its lint groups. */
export function checkGroupsOf(policy: Policy): {
  readonly tests: readonly TestGroup[];
  readonly lint: readonly string[];
} {
  const { groups } = groupView(policy);
  return {
    tests: groups.filter((g) => g.select.kind !== "lint").map(({ name, at }) => ({ name, at })),
    lint: groups.filter((g) => g.select.kind === "lint").map((g) => g.name),
  };
}

/** The snapshot, and how many test files the daemon listed (`null` when none yet). */
export function readSnapshot({ store, root, code, promotedGroups = new Set() }: SnapshotSource): {
  readonly snapshot: ImpactSnapshot;
  readonly listed: number | null;
} {
  const policy = readPolicy(root);
  const id = worktreeIdFor(root);
  const rows = store.testFileKeys.list(id);
  const closure = closureFor(store, id);
  // Row 015-108's edges: a store no daemon of that version wrote has no tables, and import reads unsplit.
  const strict = hasImportGraphTables(connectionOf(store)) ? readImportGraph(store, id) : null;
  const stale = staleReader(store, strict);
  const observed = new ObservedSets(store);
  const groups = groupView(policy);
  const on = coverageOn(policy);
  const suite = rows.map((row) => row.testFile.path);
  const present = store.fileHashes.list(id).map((row) => row.path);
  // A walk's closure takes the declared inputs of the files this worktree hashed, as the daemon's does.
  let hashed: DeclaredIndex | undefined;
  const walkPaths = closureOfWalk(() => {
    hashed ??= buildDeclaredIndex(policy.inputs, present, suite);
    return hashed;
  });
  const fallsBack = (ref: TestFileRef) => {
    const group = groups.of(ref);
    return group.at !== "manual" || promotedGroups.has(group.name);
  };
  const read = rows.map(({ testFile: ref, key }, index): ReachTestFile => {
    const runner = RUNNER_KINDS[kindOfProject(policy, ref.project)].key;
    // `usedAt` 0: reading a duration is not a lookup hit (spec 001 D8) and writes nothing.
    const atKey = store.results.byKey(key, 0);
    const ms = durationOf(atKey) ?? durationOf(store.results.newestForTestFile(ref));
    // Row 015-128: `observedModules.` holds the worker's own loads too, so only `observedDirect.` is a child's.
    const childProcess = new Set(observed.directOf(ref));
    const runtimeRead = new Set(observed.of(ref));
    const reads = [...childProcess, ...runtimeRead];
    const exact = strict?.walk(ref);
    let fileClosure =
      closure(ref) ?? (exact === undefined ? null : walkPaths(index, ref, exact, reads));
    if (fallsBack(ref)) {
      // Counts a stale walk now, so a manual group `--group` leaves alone never makes a stale notice.
      stale.graph?.walk(ref);
      fileClosure ??= stale.closure(ref, (walk) => walkPaths(index, ref, walk, reads));
    }
    return {
      ref,
      runner,
      inSuite: groups.of(ref).at !== "manual",
      seconds: ms === null ? null : ms / 1000,
      current: atKey.length > 0,
      closure: fileClosure,
      childProcess,
      runtimeRead,
      coverage: { kind: "unknown" },
    };
  });
  const coverage = readStaleCoverage(
    store,
    code,
    rows.map(({ testFile, key }, i) => ({
      ref: testFile,
      key,
      runner: (read[i] as ReachTestFile).runner,
    })),
    { current: on, counted: countedFunctions(code, id) },
  );
  // Every closure path counts as present too: a closure's declared inputs are matched again here.
  const paths = new Set(present);
  for (const test of read) for (const path of test.closure ?? []) paths.add(path);
  const declaredIndex = buildDeclaredIndex(policy.inputs, paths, suite);
  const testFiles = read.map((test, i): ImpactTestFile => {
    const { view, fresh } = coverage.views[i] ?? { view: test.coverage, fresh: false };
    const { name, at } = groups.of(test.ref);
    return { ...test, coverage: view, coverageFresh: fresh, group: { name, at } };
  });
  const snapshot: ImpactSnapshot = {
    testFiles,
    testGroups: checkGroupsOf(policy).tests,
    edits: readEdits(store),
    coverage: {
      on,
      coverageEnabled: policy.coverage.enabled,
      complexityEnabled: policy.complexity.enabled,
    },
    graph: strictFor(stale.graph, strict, fallsBack),
    modules: moduleFacts(root),
    declaredIndex,
    onStart: policy.baseline.onStart,
    stale: stale.summary(),
    staleCoverage: coverage.summary,
  };
  return { snapshot, listed: rows.length === 0 ? null : rows.length };
}

/** The fallback graph for the test files that take the fallback; the strict one for the rest. */
function strictFor(
  fallback: ImportGraph | null,
  strict: ImportGraph | null,
  fallsBack: (ref: TestFileRef) => boolean,
): ImportGraph | null {
  if (fallback === null || strict === null) return fallback;
  return { walk: (ref) => (fallsBack(ref) ? fallback.walk(ref) : strict.walk(ref)) };
}

/**
 * R1 0.1.416 (review 0.1.416 B1): a test file's closure from a stored
 * walk, when `closureFor` gives none: a peer wrote the shared closure last,
 * at its own key. The walk at this worktree's current key was written with
 * the closure the key was set from (spec 015 D11's one rule), so it is
 * trusted evidence of the closure, as valid as the result; a newer one is
 * the stale fallback's (row 015-128). Its paths are the test file, every
 * walked file and its targets, and what the key's closure adds to the
 * runner's: the declared inputs and the observed paths.
 */
function closureOfWalk(
  declared: () => DeclaredIndex,
): (
  index: number,
  ref: TestFileRef,
  walk: TestWalk,
  observed: readonly RelativePath[],
) => readonly RelativePath[] {
  return (index, ref, walk, observed) => {
    const paths = new Set<RelativePath>([ref.path, ...declared().pathsFor(index), ...observed]);
    for (const [path, targets] of walk.imports) {
      paths.add(path);
      for (const target of [...targets.static, ...targets.dynamic]) paths.add(target);
    }
    return [...paths].sort(compare);
  };
}

/** The counter's functions of a file at its current bytes (D3); `null` without a count. */
function countedFunctions(
  code: CodeStore | null,
  id: WorktreeId,
): (path: RelativePath) => readonly FunctionCount[] | null {
  const known = new Map<RelativePath, readonly FunctionCount[] | null>();
  return (path) => {
    if (code === null) return null;
    if (known.has(path)) return known.get(path) ?? null;
    const [file] = code.files.list(id, [path]);
    const count =
      file === undefined ? null : code.counts.get(file.blob, file.language, file.counterVersion);
    known.set(path, count?.functions ?? null);
    return count?.functions ?? null;
  };
}
