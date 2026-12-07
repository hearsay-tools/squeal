import { buildDeclaredIndex } from "../../src/core/reach/declared.js";
import type { CoverageView, StaleFallback } from "../../src/core/reach/types.js";
import type {
  ImpactSnapshot,
  ImpactTestFile,
  StaleCoverageSummary,
  TestGroup,
} from "../../src/core/reach/v3-types.js";
import type { ImportGraph, ImportMap } from "../../src/core/store/import-graph.js";
import type { PolicyInputs } from "../../src/core/types/policy.js";

/* Fixtures for `squeal impact` (rows 015-109, 015-135): a fake import graph and `v: 3` snapshots from plain maps. */

/**
 * Every test file's keyed walk holds `edges` (static targets by importer)
 * and `dynamic`; a file absent from both is not recorded. `environment`
 * gives each project's files and setup roots, whose walk is the same map.
 */
export function fakeGraph(
  edges: Record<string, string[]>,
  environment: Record<string, { files: string[]; roots: string[] }> = {},
  dynamic: Record<string, string[]> = {},
): ImportGraph {
  const imports: ImportMap = new Map(
    [...new Set([...Object.keys(edges), ...Object.keys(dynamic)])].map((path) => [
      path,
      { static: edges[path] ?? [], dynamic: dynamic[path] ?? [] },
    ]),
  );
  const environments = new Map(
    Object.entries(environment).map(([project, env]) => [project, { ...env, imports }]),
  );
  return { walk: (ref) => ({ imports, environment: environments.get(ref.project) }) };
}

export const UNKNOWN: CoverageView = { kind: "unknown" };
export const NONE: CoverageView = { kind: "none" };

/** A record: `called` ran a function, `loaded` loaded only, `unread` unconfirmed. */
export function record(
  called: string[],
  loaded: string[] = [],
  unread: string[] = [],
): CoverageView {
  return {
    kind: "record",
    called: new Set(called),
    loaded: new Set([...called, ...loaded]),
    unread: new Set(unread),
  };
}

export const TESTS: TestGroup = { name: "tests", at: "edit" };
export const SLOW: TestGroup = { name: "slow", at: "stop" };
export const MANUAL: TestGroup = { name: "nightly", at: "manual" };

/** A listed test file of the `tests` group; a record at its current key unless `coverageFresh` says not. */
export function testFile(
  path: string,
  closure: string[] | null,
  overrides: Partial<Omit<ImpactTestFile, "ref">> & { project?: string } = {},
): ImpactTestFile {
  const { project = "", group = TESTS, ...rest } = overrides;
  const coverage = rest.coverage ?? UNKNOWN;
  return {
    ref: { project, path },
    runner: "vitest",
    inSuite: group.at !== "manual",
    seconds: 1,
    current: true,
    closure,
    childProcess: new Set(),
    runtimeRead: new Set(),
    coverage,
    coverageFresh: coverage.kind === "record",
    group,
    ...rest,
  };
}

export interface SnapshotOptions {
  readonly graph?: ImportGraph | null;
  readonly barrels?: string[];
  /** Files that do not exist in the worktree. */
  readonly missing?: string[];
  readonly onStart?: ImpactSnapshot["onStart"];
  /** `squeal.config.json` `inputs`, matched against every closure and edited path. */
  readonly inputs?: PolicyInputs;
  readonly edits?: { at: number; paths: string[] }[];
  readonly coverageOn?: boolean;
  readonly complexityEnabled?: boolean;
  /** Test groups beyond `tests` and `slow` and the test files' own. */
  readonly groups?: TestGroup[];
  readonly stale?: StaleFallback | null;
  readonly staleCoverage?: StaleCoverageSummary | null;
}

export function snapshot(
  testFiles: ImpactTestFile[],
  {
    graph = null,
    barrels = [],
    missing = [],
    onStart = "lookup-only",
    inputs = [],
    edits = [],
    coverageOn = true,
    complexityEnabled = true,
    groups = [],
    stale = null,
    staleCoverage = null,
  }: SnapshotOptions = {},
): ImpactSnapshot {
  const present = new Set(testFiles.flatMap((t) => [t.ref.path, ...(t.closure ?? [])]));
  for (const edit of edits) for (const path of edit.paths) present.add(path);
  const testGroups = [TESTS, SLOW, ...groups, ...testFiles.map((t) => t.group)].filter(
    (g, i, all) => all.findIndex((o) => o.name === g.name) === i,
  );
  return {
    testFiles,
    testGroups,
    edits,
    coverage: { on: coverageOn, coverageEnabled: coverageOn, complexityEnabled },
    graph,
    modules: {
      barrel: (path) => barrels.includes(path),
      hasBytes: (path) => !missing.includes(path),
    },
    declaredIndex: buildDeclaredIndex(
      inputs,
      [...present].filter((p) => !missing.includes(p)),
      testFiles.map((t) => t.ref.path),
    ),
    onStart,
    stale,
    staleCoverage,
  };
}
