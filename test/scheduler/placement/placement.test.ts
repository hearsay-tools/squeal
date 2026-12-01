import { describe, expect, it } from "vitest";
import { createRunPlacement } from "../../../src/core/scheduler/placement/placement.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { PoolFull } from "../../../src/core/types/not-run.js";
import type {
  PlacementCoverageRecord,
  PlacementPorts,
  PlacementWhenLost,
  RemoteOutcome,
} from "../../../src/core/types/placement.js";
import type { CheckRunResult, RunOptions, RunReport } from "../../../src/core/types/runner.js";

/*
 * Row 026-84 (spec 026, research/run-placement.md decision 4 and slice 3):
 * every fallback and split rule of run placement over two fake hosts.
 * Each row asserts what ran here and in which log directory, the returned
 * report (including its not-run reason), the counts handed to `leftNotRun`,
 * whether `kept()` ran, and the coverage records handed on.
 */

const FILE_A: TestFileRef = { project: "unit", path: "test/a.test.ts" };
const FILE_B: TestFileRef = { project: "unit", path: "test/b.test.ts" };
const FILE_C: TestFileRef = { project: "unit", path: "test/c.test.ts" };

const COV_A: PlacementCoverageRecord = { testFile: FILE_A, record: "cov-a" };
const COV_B: PlacementCoverageRecord = { testFile: FILE_B, record: "cov-b" };

function fileKey(ref: TestFileRef): string {
  return `${ref.project}\0${ref.path}`;
}

function passResult(file: TestFileRef, tag: string): CheckRunResult {
  return {
    check: {
      kind: "test",
      project: file.project,
      testPath: file.path,
      fullName: `${tag}:${file.path}`,
    },
    outcome: "pass",
    durationMs: 5,
    location: null,
    errors: [],
  };
}

function reportOf(
  files: readonly TestFileRef[],
  tag: string,
  extra: Partial<RunReport> = {},
): RunReport {
  return {
    end: "completed",
    durationMs: 10,
    completedFiles: [...files],
    results: files.map((file) => passResult(file, tag)),
    fileErrors: [],
    failure: null,
    ...extra,
  };
}

function startupReportOf(files: readonly TestFileRef[], message: string): RunReport {
  return {
    end: "crashed",
    durationMs: 5,
    completedFiles: [],
    results: [],
    fileErrors: [],
    failure: message,
    startupFailure: {
      projects: ["unit"],
      setupFile: "test/setup.ts",
      testFiles: [...files],
      error: { name: "Error", message, stack: null, location: null, diff: null },
    },
  };
}

function deferredToFake(report: RunReport, files: readonly TestFileRef[]): RunReport {
  const startup = report.startupFailure;
  if (startup === undefined) throw new Error("deferredToFake: no startupFailure");
  return {
    ...report,
    startupFailure: { ...startup, testFiles: [...startup.testFiles, ...files] },
  };
}

function withoutFilesFake(report: RunReport, files: readonly TestFileRef[]): RunReport {
  const gone = new Set(files.map(fileKey));
  const { startupFailure, ...rest } = report;
  const startupLeft = startupFailure?.testFiles.some((f) => !gone.has(fileKey(f))) === true;
  return {
    ...rest,
    completedFiles: report.completedFiles.filter((f) => !gone.has(fileKey(f))),
    results: report.results.filter(
      (r) => !gone.has(fileKey({ project: r.check.project, path: r.check.testPath })),
    ),
    fileErrors: report.fileErrors.filter((e) => !gone.has(fileKey(e.testFile))),
    ...(startupLeft ? { startupFailure } : {}),
  };
}

function recordsWithoutFake(
  records: readonly PlacementCoverageRecord[],
  without: readonly TestFileRef[],
): PlacementCoverageRecord[] {
  const gone = new Set(without.map(fileKey));
  return records.filter((r) => !gone.has(fileKey(r.testFile)));
}

const POOL_FULL: PoolFull = { pool: "lan-1", counts: "2/2", whenFull: "not-run" };

const LOST_REPORT: RunReport = {
  end: "crashed",
  durationMs: 0,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure:
    'remote box unreachable during the run of 1 files (the host ended); not run here (whenLost "not-run"); waits retry once box reconnects or run squeal retry',
  notRun: {
    kind: "remote-lost",
    remote: "box",
    files: 1,
    why: "the host ended",
    whenLost: "not-run",
  },
};

const CANCELLED_REPORT: RunReport = {
  end: "completed",
  durationMs: 0,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure: "cancelled while it waited for permits",
  notRun: { kind: "cancelled" },
};

interface HereCall {
  readonly files: readonly TestFileRef[];
  readonly dir: string;
}

interface CoverageCall {
  readonly runId: string;
  readonly records: readonly PlacementCoverageRecord[];
}

interface TableRow {
  readonly name: string;
  readonly files: readonly TestFileRef[];
  readonly takes?: boolean;
  readonly split?: {
    readonly here: readonly TestFileRef[];
    readonly there: readonly TestFileRef[];
  };
  readonly guard?: readonly TestFileRef[];
  readonly whenLost: PlacementWhenLost;
  readonly poolFull?: (setWhenLost: (next: PlacementWhenLost) => void) => Promise<PoolFull | null>;
  readonly refusal?: string | null;
  readonly outcome?: RemoteOutcome | null;
  readonly remoteCoverage?: readonly PlacementCoverageRecord[];
  readonly abortSignal?: boolean;
  readonly abortStop?: boolean;
  readonly abortStopAfterHere?: boolean;
  readonly hereReport?: (files: readonly TestFileRef[], dir: string) => RunReport;
  readonly directReport?: (files: readonly TestFileRef[]) => RunReport;
  readonly expected: {
    readonly directCalls: readonly (readonly TestFileRef[])[];
    readonly hereCalls: readonly HereCall[];
    readonly report: RunReport;
    readonly notRunCounts: readonly number[];
    readonly keptCount: number;
    readonly coverageCalls: readonly CoverageCall[];
    readonly poolFullCalls?: number;
    readonly remoteRunCalls?: number;
    readonly callOrder?: readonly string[];
  };
}

const ROWS: readonly TableRow[] = [
  {
    name: "not-this-tier",
    files: [FILE_A],
    takes: false,
    whenLost: "not-run",
    expected: {
      directCalls: [[FILE_A]],
      hereCalls: [],
      report: reportOf([FILE_A], "direct"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      remoteRunCalls: 0,
    },
  },
  {
    name: "split-all-here",
    files: [FILE_A],
    split: { here: [FILE_A], there: [] },
    whenLost: "not-run",
    expected: {
      directCalls: [[FILE_A]],
      hereCalls: [],
      report: reportOf([FILE_A], "direct"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      remoteRunCalls: 0,
    },
  },
  {
    name: "all-there-ran",
    files: [FILE_A],
    whenLost: "not-run",
    outcome: reportOf([FILE_A], "remote"),
    remoteCoverage: [COV_A],
    expected: {
      directCalls: [],
      hereCalls: [],
      report: reportOf([FILE_A], "remote"),
      notRunCounts: [],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_A] }],
      remoteRunCalls: 1,
    },
  },
  {
    name: "mixed-first",
    files: [FILE_A, FILE_B],
    split: { here: [FILE_A], there: [FILE_B] },
    whenLost: "not-run",
    outcome: reportOf([FILE_B], "remote"),
    remoteCoverage: [COV_B],
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "repository" }],
      report: {
        end: "completed",
        durationMs: 20,
        completedFiles: [FILE_A, FILE_B],
        results: [passResult(FILE_A, "here:repository"), passResult(FILE_B, "remote")],
        fileErrors: [],
        failure: null,
      },
      notRunCounts: [],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_B] }],
      remoteRunCalls: 1,
      callOrder: ["here:repository", "remote"],
    },
  },
  {
    name: "mixed-stopped",
    files: [FILE_A, FILE_B],
    split: { here: [FILE_A], there: [FILE_B] },
    whenLost: "not-run",
    abortStopAfterHere: true,
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "repository" }],
      report: reportOf([FILE_A], "here:repository"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      remoteRunCalls: 0,
    },
  },
  {
    name: "mixed-setup-failed",
    files: [FILE_A, FILE_B],
    split: { here: [FILE_A], there: [FILE_B] },
    whenLost: "not-run",
    hereReport: (files) => startupReportOf(files, "here setup failed"),
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "repository" }],
      report: startupReportOf([FILE_A, FILE_B], "here setup failed"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      remoteRunCalls: 0,
    },
  },
  {
    name: "unavailable-local",
    files: [FILE_A],
    whenLost: "local",
    poolFull: async () => null,
    outcome: null,
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "here" }],
      report: reportOf([FILE_A], "here:here"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "unavailable-full",
    files: [FILE_A, FILE_B],
    whenLost: "not-run",
    poolFull: async () => POOL_FULL,
    outcome: null,
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "not-run"); not run here',
        notRun: {
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "2/2",
          whenFull: "not-run",
        },
      },
      notRunCounts: [2],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "unavailable-refused",
    files: [FILE_A],
    whenLost: "not-run",
    poolFull: async () => null,
    refusal: "degraded disk: 12 MB/s",
    outcome: null,
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")',
        notRun: { kind: "remote-refused", remote: "box", why: "degraded disk: 12 MB/s" },
      },
      notRunCounts: [1],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "unavailable-unreachable",
    files: [FILE_A],
    whenLost: "not-run",
    poolFull: async () => null,
    refusal: null,
    outcome: null,
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box unreachable; not run here (whenLost "not-run")',
        notRun: { kind: "remote-unreachable", remote: "box" },
      },
      notRunCounts: [1],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "refused",
    files: [FILE_A],
    whenLost: "not-run",
    poolFull: async () => POOL_FULL,
    outcome: { refused: "tree differs" },
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box refused (tree differs); not run here (whenLost "not-run")',
        notRun: { kind: "remote-refused", remote: "box", why: "tree differs" },
      },
      notRunCounts: [1],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 0,
    },
  },
  {
    name: "refused-local",
    files: [FILE_A],
    whenLost: "local",
    poolFull: async () => POOL_FULL,
    outcome: { refused: "tree differs" },
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "here" }],
      report: reportOf([FILE_A], "here:here"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 0,
    },
  },
  {
    name: "cancelled",
    files: [FILE_A],
    whenLost: "not-run",
    outcome: { cancelled: CANCELLED_REPORT },
    expected: {
      directCalls: [],
      hereCalls: [],
      report: CANCELLED_REPORT,
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
    },
  },
  {
    name: "lost-local",
    files: [FILE_A],
    whenLost: "local",
    poolFull: async () => null,
    outcome: { lost: LOST_REPORT },
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_A], dir: "here" }],
      report: reportOf([FILE_A], "here:here"),
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "lost-local-full",
    files: [FILE_A],
    whenLost: "local",
    // K11: a run lost under `local` asks the pool, and a full pool that flips `whenLost` leaves it not run.
    poolFull: async (setWhenLost) => {
      setWhenLost("not-run");
      return POOL_FULL;
    },
    outcome: { lost: LOST_REPORT },
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "not-run"); not run here',
        notRun: {
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "2/2",
          whenFull: "not-run",
        },
      },
      notRunCounts: [1],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
  {
    name: "lost-local-cancelled",
    files: [FILE_A],
    whenLost: "local",
    abortSignal: true,
    poolFull: async () => null,
    outcome: { lost: LOST_REPORT },
    expected: {
      directCalls: [],
      hereCalls: [],
      report: LOST_REPORT,
      notRunCounts: [],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 0,
    },
  },
  {
    name: "lost-not-run",
    files: [FILE_A, FILE_B],
    whenLost: "not-run",
    poolFull: async () => null,
    outcome: { lost: LOST_REPORT },
    expected: {
      directCalls: [],
      hereCalls: [],
      report: LOST_REPORT,
      notRunCounts: [2],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 0,
    },
  },
  {
    name: "kept-guard",
    files: [FILE_A, FILE_B],
    whenLost: "not-run",
    outcome: reportOf([FILE_A, FILE_B], "remote"),
    guard: [FILE_B],
    remoteCoverage: [COV_A, COV_B],
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_B], dir: "here" }],
      report: {
        end: "completed",
        durationMs: 20,
        completedFiles: [FILE_A, FILE_B],
        results: [passResult(FILE_A, "remote"), passResult(FILE_B, "here:here")],
        fileErrors: [],
        failure: null,
      },
      notRunCounts: [],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_A] }],
    },
  },
  {
    name: "kept-setup-failed",
    files: [FILE_A, FILE_B, FILE_C],
    whenLost: "local",
    outcome: {
      partial: startupReportOf([FILE_A], "remote setup failed"),
      refused: "git-ignored",
      files: [FILE_C],
    },
    guard: [FILE_B],
    remoteCoverage: [COV_A, COV_B],
    expected: {
      directCalls: [],
      hereCalls: [],
      report: startupReportOf([FILE_A, FILE_B, FILE_C], "remote setup failed"),
      notRunCounts: [],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_A] }],
    },
  },
  {
    name: "kept-refused-local",
    files: [FILE_A, FILE_B],
    whenLost: "local",
    outcome: {
      partial: reportOf([FILE_A], "remote"),
      refused: "git-ignored",
      files: [FILE_B],
    },
    remoteCoverage: [COV_A],
    expected: {
      directCalls: [],
      hereCalls: [{ files: [FILE_B], dir: "here" }],
      report: {
        end: "completed",
        durationMs: 20,
        completedFiles: [FILE_A, FILE_B],
        results: [passResult(FILE_A, "remote"), passResult(FILE_B, "here:here")],
        fileErrors: [],
        failure: null,
      },
      notRunCounts: [],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_A] }],
    },
  },
  {
    name: "kept-refused-not-run",
    files: [FILE_A, FILE_B],
    whenLost: "not-run",
    outcome: {
      partial: reportOf([FILE_A], "remote"),
      refused: "git-ignored",
      files: [FILE_B],
    },
    remoteCoverage: [COV_A],
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        ...reportOf([FILE_A], "remote"),
        failure: 'remote box refused (git-ignored); not run here (whenLost "not-run")',
        notRun: { kind: "remote-refused", remote: "box", why: "git-ignored" },
      },
      notRunCounts: [1],
      keptCount: 1,
      coverageCalls: [{ runId: "run-1", records: [COV_A] }],
    },
  },
  {
    name: "policy-read-after-pool",
    files: [FILE_A],
    whenLost: "local",
    poolFull: async (setWhenLost) => {
      setWhenLost("not-run");
      return POOL_FULL;
    },
    outcome: null,
    expected: {
      directCalls: [],
      hereCalls: [],
      report: {
        end: "crashed",
        durationMs: 0,
        completedFiles: [],
        results: [],
        fileErrors: [],
        failure: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "not-run"); not run here',
        notRun: {
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "2/2",
          whenFull: "not-run",
        },
      },
      notRunCounts: [1],
      keptCount: 0,
      coverageCalls: [],
      poolFullCalls: 1,
    },
  },
];

describe("createRunPlacement table (row 026-84)", () => {
  it.each(ROWS)("$name", async (row) => {
    let currentWhenLost = row.whenLost;
    const directCalls: (readonly TestFileRef[])[] = [];
    const hereCalls: HereCall[] = [];
    const notRunCounts: number[] = [];
    const coverageCalls: CoverageCall[] = [];
    const callOrder: string[] = [];
    const logs: string[] = [];
    let keptCount = 0;
    let poolFullCalls = 0;
    let remoteRunCalls = 0;

    const signalController = new AbortController();
    const stopController = new AbortController();
    if (row.abortSignal) signalController.abort();
    if (row.abortStop) stopController.abort();

    const runOptions: RunOptions = {
      runId: "run-1",
      logDir: "/tmp/squeal-placement-test/run-1",
      timeoutMs: 30_000,
      signal: signalController.signal,
      stop: stopController.signal,
    };

    const poolFull = row.poolFull;
    const ports: PlacementPorts = {
      target: "box",
      local: {
        direct: async (files) => {
          directCalls.push([...files]);
          callOrder.push("direct");
          return row.directReport ? row.directReport(files) : reportOf(files, "direct");
        },
        run: async (files, _run, dir) => {
          hereCalls.push({ files: [...files], dir });
          callOrder.push(`here:${dir}`);
          if (row.abortStopAfterHere) stopController.abort();
          return row.hereReport ? row.hereReport(files, dir) : reportOf(files, `here:${dir}`);
        },
      },
      there: {
        takes: () => row.takes ?? true,
        refresh: async () => {},
        beforeSplit: () => null,
        run: async () => {
          remoteRunCalls++;
          callOrder.push("remote");
          return row.outcome ?? null;
        },
        refusal: () => row.refusal ?? null,
        kept: () => {
          keptCount++;
        },
        leftNotRun: (count) => {
          notRunCounts.push(count);
        },
        coverage: () => row.remoteCoverage ?? [],
      },
      route: {
        split: (files) => row.split ?? { here: [], there: files },
        guard: () => row.guard ?? [],
      },
      policy: {
        whenLost: () => currentWhenLost,
        ...(poolFull === undefined
          ? {}
          : {
              full: () => {
                poolFullCalls++;
                return poolFull((next) => {
                  currentWhenLost = next;
                });
              },
            }),
      },
      log: (text) => {
        logs.push(text);
      },
      coverage: (runId, records) => {
        coverageCalls.push({ runId, records: [...records] });
      },
      deferredTo: deferredToFake,
      withoutFiles: withoutFilesFake,
      recordsWithout: recordsWithoutFake,
    };

    const placement = createRunPlacement(ports);
    const report = await placement.run(row.files, runOptions);

    expect(directCalls).toStrictEqual(row.expected.directCalls);
    expect(hereCalls).toStrictEqual(row.expected.hereCalls);
    expect(report).toStrictEqual(row.expected.report);
    expect(notRunCounts).toStrictEqual(row.expected.notRunCounts);
    expect(keptCount).toBe(row.expected.keptCount);
    expect(coverageCalls).toStrictEqual(row.expected.coverageCalls);
    if (row.expected.poolFullCalls !== undefined) {
      expect(poolFullCalls).toBe(row.expected.poolFullCalls);
    }
    if (row.expected.remoteRunCalls !== undefined) {
      expect(remoteRunCalls).toBe(row.expected.remoteRunCalls);
    }
    if (row.expected.callOrder !== undefined) {
      expect(callOrder).toStrictEqual(row.expected.callOrder);
    }
  });

  it("awaits beforeSplit before calling route.split, and skips the wait when null", async () => {
    const order: string[] = [];
    let releaseWait!: () => void;
    const waitPromise = new Promise<void>((resolve) => {
      releaseWait = resolve;
    });

    const placement = createRunPlacement({
      target: "box",
      local: {
        direct: async (files) => reportOf(files, "direct"),
        run: async (files, _run, dir) => reportOf(files, `here:${dir}`),
      },
      there: {
        takes: () => true,
        refresh: async () => {
          order.push("refresh");
        },
        beforeSplit: () => {
          order.push("beforeSplit");
          return waitPromise;
        },
        run: async (files) => {
          order.push("remote");
          return reportOf(files, "remote");
        },
        refusal: () => null,
        kept: () => {},
        leftNotRun: () => {},
        coverage: () => [],
      },
      route: {
        split: (files) => {
          order.push("split");
          return { here: [], there: files };
        },
        guard: () => [],
      },
      policy: { whenLost: () => "not-run" },
      log: () => {},
      deferredTo: deferredToFake,
      withoutFiles: withoutFilesFake,
      recordsWithout: recordsWithoutFake,
    });

    const pending = placement.run([FILE_A], {
      runId: "run-wait",
      logDir: "/tmp/squeal-placement-test/run-wait",
      timeoutMs: 30_000,
    });
    await Promise.resolve();
    await Promise.resolve();
    expect(order).toStrictEqual(["refresh", "beforeSplit"]);
    releaseWait();
    await pending;
    expect(order).toStrictEqual(["refresh", "beforeSplit", "split", "remote"]);
  });

  it("treats a rejecting policy.full as not full", async () => {
    const placement = createRunPlacement({
      target: "box",
      local: {
        direct: async (files) => reportOf(files, "direct"),
        run: async (files, _run, dir) => reportOf(files, `here:${dir}`),
      },
      there: {
        takes: () => true,
        refresh: async () => {},
        beforeSplit: () => null,
        run: async () => null,
        refusal: () => null,
        kept: () => {},
        leftNotRun: () => {},
        coverage: () => [],
      },
      route: {
        split: (files) => ({ here: [], there: files }),
        guard: () => [],
      },
      policy: {
        whenLost: () => "not-run",
        full: async () => {
          throw new Error("pool lock failed");
        },
      },
      log: () => {},
      deferredTo: deferredToFake,
      withoutFiles: withoutFilesFake,
      recordsWithout: recordsWithoutFake,
    });

    const report = await placement.run([FILE_A], {
      runId: "run-reject",
      logDir: "/tmp/squeal-placement-test/run-reject",
      timeoutMs: 30_000,
    });
    expect(report.notRun).toStrictEqual({ kind: "remote-unreachable", remote: "box" });
  });
});
