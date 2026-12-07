import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";
import { type ConfigKey, KINDS, RUNNER_KINDS } from "../types/runner-kinds.js";
import { simulateCuts } from "./cuts.js";
import { bucketFacts, fileFacts, groupFacts, testFileFacts } from "./facts.js";
import { automatic, buildReachModel, type ReachModel, ROUTE } from "./multi-path.js";
import { namedFiles, page } from "./named.js";
import { proposals } from "./proposals.js";
import { rankCandidateCuts } from "./rank.js";
import { REACH_REPORT_VERSION, type ReachReport } from "./report-types.js";
import { staleFallback } from "./stale.js";
import {
  type CoverageSource,
  type CutSpec,
  type ImpactSnapshot,
  NO_CUT,
  type TestFileFact,
} from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-135): the `v: 3` report.
 * Facts first: the groups, the mechanisms' buckets, the exact candidate
 * cuts (or, with cut flags, one combined simulation), the files by the
 * window's edits and by one edit, and the test files. No advice: the
 * `/squeal:optimize` skill reads the code and judges the cuts.
 */

export interface ReportOptions {
  /** Named files or folders, given in full; `null` for the ranked parts only. */
  readonly paths: readonly RelativePath[] | null;
  /** Entries per list, and test files per named file; `null` for every one. */
  readonly limit: number | null;
  /** Entries each list and each named file's test files skip first (row 015-129); `0` by default. */
  readonly offset?: number;
  /** How the text names the CLI (`statusCommand`). */
  readonly command: string;
  /** Test files the daemon listed; `null` when it listed none yet. */
  readonly listed: number | null;
  /** `--cut`, `--without-input` and `--group`, applied together; `null` or absent with none. */
  readonly spec?: CutSpec | null;
}

export function buildReport(snapshot: ImpactSnapshot, options: ReportOptions): ReachReport {
  const model = buildReachModel(snapshot);
  const suite = suiteOf(snapshot);
  const spec = options.spec ?? null;
  const history = hasHistory(snapshot, suite, spec);
  const totals = simulateCuts(model, NO_CUT, 0).before;
  const times = model.kept.map((e) => e.at);
  const coverageSource = sourceOf(snapshot);
  const limit = options.limit ?? Number.POSITIVE_INFINITY;
  const offset = options.offset ?? 0;
  const facts = history ? fileFacts(model) : [];
  const present = facts.filter((f) => snapshot.modules.hasBytes(f.path));
  const byEdits = present
    .filter((f) => f.editSeconds > 0)
    .sort(
      (a, b) => b.editSeconds - a.editSeconds || b.seconds - a.seconds || compare(a.path, b.path),
    );
  const tests = history ? testFileFacts(model).sort(byTestCost) : [];
  const cuts = history && spec === null && options.paths === null ? rankCandidateCuts(model) : [];
  const [cutPage, moreCuts] = page(cuts, offset, limit);
  const [filePage, moreFiles] = page(present, offset, limit);
  const [editPage, moreByEdits] = page(byEdits, offset, limit);
  const [testPage, moreTestFiles] = page(tests, offset, limit);
  const head = { history, suite, coverageSource };
  return {
    v: REACH_REPORT_VERSION,
    ...head,
    window:
      times.length === 0
        ? null
        : {
            from: Math.min(...times),
            to: Math.max(...times),
            edits: times.length,
            rerunSeconds: totals.windowSeconds,
            editMomentSeconds: totals.editMomentSeconds,
          },
    stale: staleFallback(snapshot.stale, snapshot.staleCoverage),
    coverage: snapshot.coverage.on ? "on" : "off",
    unmeasured: unmeasured(snapshot),
    edges: snapshot.graph !== null,
    notRecorded: history ? notRecorded(model) : 0,
    absent: facts.length - present.length,
    offset,
    groups: history ? groupFacts(model) : [],
    buckets: history ? bucketFacts(model) : [],
    cuts: cutPage,
    totalCuts: cuts.length,
    moreCuts,
    byEdits: editPage,
    totalByEdits: byEdits.length,
    moreByEdits,
    files: filePage,
    totalFiles: present.length,
    moreFiles,
    testFiles: testPage,
    totalTestFiles: tests.length,
    moreTestFiles,
    ...(options.paths === null || !history
      ? {}
      : {
          named: namedFiles(model, facts, options.paths, {
            limit,
            offset,
            window: totals.windowSeconds,
          }),
        }),
    ...(spec === null || !history ? {} : { simulation: simulateCuts(model, spec) }),
    proposals: proposals(snapshot, head, options),
  };
}

/** Whether any participating group (or manual-only suite) has recorded durations. */
function hasHistory(
  snapshot: ImpactSnapshot,
  suite: ReachReport["suite"],
  spec: CutSpec | null,
): boolean {
  if (suite.testFiles > 0 && suite.withoutSeconds < suite.testFiles) return true;
  if (suite.testFiles === 0 && snapshot.testFiles.some((t) => t.seconds !== null)) return true;
  if (spec === null) return false;
  const promoted = new Set(spec.groups.filter((g) => automatic(g.at)).map((g) => g.name));
  return (
    promoted.size > 0 &&
    snapshot.testFiles.some((t) => promoted.has(t.group.name) && t.seconds !== null)
  );
}

/** The automatic suite: groups at a moment other than `manual` (spec 019). */
function suiteOf(snapshot: ImpactSnapshot): ReachReport["suite"] {
  const suite = snapshot.testFiles.filter((t) => automatic(t.group.at));
  return {
    testFiles: suite.length,
    seconds: suite.reduce((sum, t) => sum + (t.seconds ?? 0), 0),
    withoutSeconds: suite.filter((t) => t.seconds === null).length,
    withoutClosure: suite.filter((t) => t.closure === null).length,
    leftOut: snapshot.testFiles.length - suite.length,
  };
}

/** Where the report's coverage came from (row 015-134). */
function sourceOf(snapshot: ImpactSnapshot): CoverageSource {
  const fresh = snapshot.testFiles.some((t) => t.coverageFresh);
  const stale = snapshot.staleCoverage !== null;
  if (fresh) return stale ? "mixed" : "current";
  return stale ? "stale" : "none";
}

/** The runners of the suite whose test files read `unknown` while coverage is on. */
function unmeasured(snapshot: ImpactSnapshot): string[] {
  if (!snapshot.coverage.on) return [];
  const names = snapshot.testFiles
    .filter((t) => automatic(t.group.at) && t.coverage.kind === "unknown")
    .map((t) => runnerName(t.runner));
  return [...new Set(names)].sort(compare);
}

const WALKED = ROUTE.importWalk | ROUTE.setupWalk;
const UNWALKED = ROUTE.unwalked | ROUTE.setupUnwalked;

/**
 * Pairs that read `import`, path not recorded yet: a module with bytes that
 * an automatic test file re-runs on through its closure or setup, which no
 * stored walk reaches, of a test file whose runner stores walks (Vitest, or
 * one with a walk). Only a module with bytes is a gap (015-116, P2).
 */
function notRecorded(model: ReachModel): number {
  if (model.snapshot.graph === null) return 0;
  let n = 0;
  for (const test of model.tests) {
    if (!automatic(test.file.group.at)) continue;
    if (test.file.runner !== "vitest" && test.imports === null) continue;
    for (const [path, bits] of test.routes) {
      if (
        (bits & UNWALKED) !== 0 &&
        (bits & WALKED) === 0 &&
        model.snapshot.modules.hasBytes(path)
      ) {
        n++;
      }
    }
  }
  return n;
}

/** The test files the window's edits re-ran most first, then those that load most and call least. */
function byTestCost(a: TestFileFact, b: TestFileFact): number {
  const edit = (t: TestFileFact) => (t.seconds ?? 0) * t.edits;
  const uncalled = (t: TestFileFact) => (t.seconds ?? 0) * (t.sources - (t.called ?? 0));
  return (
    edit(b) - edit(a) ||
    uncalled(b) - uncalled(a) ||
    compare(a.path, b.path) ||
    compare(a.project, b.project)
  );
}

function runnerName(key: ConfigKey): string {
  for (const kind of KINDS) {
    if (RUNNER_KINDS[kind].key === key) return RUNNER_KINDS[kind].name;
  }
  return key;
}
