import { appendFileSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import { readHead } from "../../src/core/daemon-loop/head.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import type { SchedulerOptions } from "../../src/core/scheduler/options.js";
import { createScheduler } from "../../src/core/scheduler/scheduler.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { CheckPriority } from "../../src/core/types/check-groups.js";
import type { AbsolutePath, EpochMs } from "../../src/core/types/common.js";
import { daemonIncarnation } from "../../src/core/types/daemon.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RevisionTrigger } from "../../src/core/types/revision.js";
import type { RunnerAdapter, RunOptions, RunReport } from "../../src/core/types/runner.js";
import { declareTraits, type RunnerTraits } from "../../src/core/types/runner-traits.js";
import type { Rest, Scheduler } from "../../src/core/types/scheduler.js";
import type { Store } from "../../src/core/types/store.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";
import { countCalls, type QuietOptions, quiet, RunnerCalls } from "../helpers/quiet-point.js";
import { harnessClock, type VirtualClock } from "../helpers/virtual-clock.js";
import { claimRepo } from "./claims-fixture.js";
import { RecordingSink } from "./recording-sink.js";

/*
 * Task 011-22 (spec 011 C4 step 4 as amended 2026-10-20): worktrees of one
 * repository whose test files import plain source files, a real store and a
 * real per-user pool, and a fake runner whose files report fixed last-known
 * durations. A run takes each file's `realMs` on the next free of its
 * workers (its grant, else one per file) and honours a cancel: the files
 * that ended before it complete, the rest do not.
 */

export interface CatchUpFile {
  /** `""` when absent; project p's environment file is `p.config.json`, the root's `config.json`. */
  readonly project?: string;
  readonly path: string;
  /** The duration its results report, in ms. */
  readonly ms: number;
  /** What a run of it takes, in ms; 0 when absent. */
  readonly realMs?: number;
  /** Source paths its closure holds beside itself, each imported in one hop. */
  readonly imports: readonly string[];
  /** Source paths its closure holds that it reaches through another module (task 011-25). */
  readonly through?: readonly string[];
}

export interface CatchUpRun {
  readonly files: readonly TestFileRef[];
  /** `RunOptions.workers`: the tier's grant, absent for an edit's tier. */
  readonly workers: number | undefined;
  /** `RunOptions.lane`: the instance it ran in (a beside lane, row 011-269). */
  readonly lane: string | undefined;
  /** `RunOptions.background`: a run that may go remote (spec 021 D12, row 021-14). */
  readonly background: boolean;
  /** `RunOptions.priority`: its group's (spec 019 D3, row 019-18). */
  readonly priority: CheckPriority | undefined;
  readonly startedAt: number;
  endedAt: number | null;
  cancelled: boolean;
  completed: readonly TestFileRef[];
}

type Hooks = Pick<CatchUpOptions, "lane" | "tierWidth" | "besideBacklog" | "backlogSlot"> & {
  /** `false`: a run ignores its `signal`, as node:test and pytest do; only `stop` ends it. */
  readonly cancels?: boolean;
};

const refOf = (file: CatchUpFile): TestFileRef => ({
  project: file.project ?? "",
  path: file.path,
});

/** `promise`, or the abort of `signal`, whichever comes first. */
function until(promise: Promise<unknown>, signal: AbortSignal | undefined): Promise<unknown> {
  if (signal === undefined) return promise;
  if (signal.aborted) return Promise.resolve();
  return Promise.race([
    promise,
    new Promise((resolve) => signal.addEventListener("abort", resolve, { once: true })),
  ]);
}

export class CatchUpRunner implements RunnerAdapter {
  readonly name = "catch-up";
  readonly adapterVersion = "1";
  readonly runs: CatchUpRun[] = [];
  /** Runs in flight. */
  active = 0;
  readonly failing = new Set<string>();
  /** Called with a run's files as it starts. */
  beforeRun: ((files: readonly TestFileRef[]) => void) | null = null;
  /** A run's own hold, before the shared one: it waits for the promise, or its cancel (row 011-269). */
  holdOf: ((run: CatchUpRun) => Promise<void> | undefined) | null = null;
  /**
   * Row 011-368: a run's own early end. Its files complete when the promise
   * resolves, before their `realMs`; a cancel still ends it first.
   */
  finishOf: ((run: CatchUpRun) => Promise<void> | undefined) | null = null;
  readonly traits: RunnerTraits;
  #gate: { shut: Promise<void>; open: () => void } | null = null;
  readonly #byPath: ReadonlyMap<string, CatchUpFile>;
  readonly #cancels: boolean;

  constructor(
    private readonly files: readonly CatchUpFile[],
    { cancels = true, ...traits }: Hooks = {},
  ) {
    this.#byPath = new Map(files.map((f) => [f.path, f]));
    this.#cancels = cancels;
    this.traits = declareTraits(traits);
  }

  /** Later runs wait until `release` or their cancel. */
  hold(): void {
    let open = () => {};
    const shut = new Promise<void>((resolve) => {
      open = resolve;
    });
    this.#gate ??= { shut, open };
  }

  release(): void {
    this.#gate?.open();
    this.#gate = null;
  }

  /** The runs that held `path`, in start order. */
  runsOf(path: string): CatchUpRun[] {
    return this.runs.filter((run) => run.files.some((f) => f.path === path));
  }

  /** The lanes the scheduler released (`RunnerAdapter.releaseLane`), in order. */
  readonly released: string[] = [];
  releaseLane = async (lane: string) => {
    this.released.push(lane);
  };
  invalidate = async () => ({ recreatedProjects: [] });
  /** The runner's split (task 011-25): a changed file or a one-hop import is direct, `through` transitive. */
  affected = async (changed: readonly string[]) => {
    const hit = (paths: readonly string[] = []) => paths.some((path) => changed.includes(path));
    const direct = this.files.filter((f) => changed.includes(f.path) || hit(f.imports));
    const transitive = this.files.filter((f) => !direct.includes(f) && hit(f.through));
    return { direct: direct.map(refOf), transitive: transitive.map(refOf) };
  };
  closure = async (testFile: TestFileRef) => {
    const file = this.#byPath.get(testFile.path);
    return { testFile, paths: [testFile.path, ...(file?.imports ?? []), ...(file?.through ?? [])] };
  };
  enumerate = async () => [];
  testFiles = async () => this.files.map(refOf);
  environment = async () =>
    [...new Set(this.files.map((f) => f.project ?? ""))].map((project) => ({
      project,
      runnerName: "catch-up",
      runnerVersion: "1",
      adapterVersion: "1",
      resolvedConfig: "{}",
      files: [configOf(project)],
    }));
  close = async () => {};

  async run(files: readonly TestFileRef[], options: RunOptions): Promise<RunReport> {
    const run: CatchUpRun = {
      files: [...files],
      workers: options.workers,
      lane: options.lane,
      background: options.background === true,
      priority: options.priority,
      startedAt: performance.now(),
      endedAt: null,
      cancelled: false,
      completed: [],
    };
    this.runs.push(run);
    this.beforeRun?.(files);
    this.active += 1;
    const signals = [this.#cancels ? options.signal : undefined, options.stop].filter(
      (s) => s !== undefined,
    );
    const signal = signals.length > 0 ? AbortSignal.any(signals) : undefined;
    try {
      const gate = this.holdOf?.(run) ?? this.#gate?.shut;
      if (gate !== undefined) await until(gate, signal);
      const free = Array.from({ length: Math.max(1, options.workers ?? files.length) }, () => 0);
      const ends = files.map((f) => {
        const at = Math.min(...free);
        const i = free.indexOf(at);
        free[i] = at + (this.#byPath.get(f.path)?.realMs ?? 0);
        return free[i] ?? 0;
      });
      const began = performance.now();
      if (!signal?.aborted) {
        let timer: ReturnType<typeof setTimeout> | undefined;
        const slept = new Promise((r) => {
          timer = setTimeout(r, Math.max(0, ...free));
        });
        const early = this.finishOf?.(run);
        try {
          await until(early === undefined ? slept : Promise.race([slept, early]), signal);
        } finally {
          clearTimeout(timer);
        }
      }
      run.cancelled = signal?.aborted === true;
      const elapsed = run.cancelled ? performance.now() - began : Number.POSITIVE_INFINITY;
      run.completed =
        gate !== undefined && run.cancelled
          ? []
          : files.filter((_, i) => (ends[i] ?? 0) <= elapsed);
    } finally {
      this.active -= 1;
      run.endedAt = performance.now();
    }
    return this.#report(run);
  }

  #report(run: CatchUpRun): RunReport {
    return {
      end: "completed",
      durationMs: (run.endedAt ?? run.startedAt) - run.startedAt,
      completedFiles: run.completed,
      results: run.completed.map((testFile) => {
        const failing = this.failing.has(testFile.path);
        return {
          check: {
            kind: "test" as const,
            project: testFile.project,
            testPath: testFile.path,
            fullName: "runs",
          },
          outcome: failing ? ("fail" as const) : ("pass" as const),
          durationMs: this.#byPath.get(testFile.path)?.ms ?? 1,
          location: null,
          errors: failing
            ? [{ name: "Error", message: "no", stack: null, location: null, diff: null }]
            : [],
        };
      }),
      fileErrors: [],
      failure: run.cancelled ? "cancelled" : null,
    };
  }
}

export interface CatchUpOptions {
  readonly files: readonly CatchUpFile[];
  readonly hostSlots: number;
  readonly tierSize?: number;
  readonly backlogTierSize?: number;
  readonly timeoutMs?: number | null;
  readonly policy?: Partial<Policy>;
  readonly lane?: (testFile: TestFileRef) => string;
  readonly tierWidth?: (testFile: TestFileRef, grant: number) => number;
  readonly besideBacklog?: (testFile: TestFileRef) => boolean;
  readonly backlogSlot?: (testFile: TestFileRef) => number | null;
  /** `false`: runs ignore a cancel, as node:test's and pytest's do. */
  readonly cancels?: boolean;
  /**
   * Row 026-108 R3: the registered daemon's start token, which makes its
   * incarnation (`daemonIncarnation`) and the scheduler's `incarnation`.
   * Absent: a daemon with no token, and a scheduler with no incarnation.
   */
  readonly token?: string;
  /** `SchedulerOptions.runnerPartMs`: the bound on one runner-part call. */
  readonly runnerPartMs?: number;
  /** `SchedulerOptions.resumesRest`: the start resumes a rest (row 011-91). */
  readonly resumesRest?: boolean;
  /** The scheduler's calendar time on the host's clock (rows 011-94, 011-369); its wakes keep the host's elapsed time. */
  readonly now?: () => number;
  /**
   * Row 011-353: `"virtual"`, the scheduler's clock is a prompt virtual
   * clock from the host's time now, or the virtual clock given; `now` is
   * then not read. Absent, the host's clock with `now` as its calendar time.
   */
  readonly clock?: "virtual" | VirtualClock;
  /** Further `SchedulerOptions`: the runtime directory, the slow tier's (rows 011-106, 004). */
  readonly scheduler?: Pick<
    SchedulerOptions,
    | "runtimeDir"
    | "onReinstall"
    | "slow"
    | "runnerGate"
    | "dormantListing"
    | "log"
    | "onRunRecorded"
    | "hasher"
    | "busyWaits"
    | "busySliceMs"
    | "reloadPolicy"
  >;
  /** The scheduler's runner made from the fake one, as the daemon wraps its own (row 019-18). */
  readonly wrapRunner?: (runner: CatchUpRunner) => RunnerAdapter;
}

/** Project `project`'s environment file. */
export const configOf = (project: string) =>
  project === "" ? "config.json" : `${project}.config.json`;

export interface CatchUpRepo {
  readonly main: string;
  readonly other: string;
  /** The per-user pool every side of the repository shares. */
  readonly poolDir: string;
}

/**
 * A repository holding `files`, the sources they import, `config.json` and
 * the `others` paths (a declared input, say), and one worktree beside.
 */
export function catchUpRepo(
  files: readonly CatchUpFile[],
  others: readonly string[] = [],
): CatchUpRepo {
  const extra: Record<string, string> = {};
  for (const path of others) extra[path] = `// ${path}\n`;
  for (const file of files) {
    extra[configOf(file.project ?? "")] = "{}\n";
    extra[file.path] = `// ${file.path}\n`;
    for (const source of [...file.imports, ...(file.through ?? [])])
      extra[source] = `// ${source}\n`;
  }
  const { main, other } = claimRepo(0, extra, 1);
  const pool = realpathSync(mkdtempSync(join(tmpdir(), "squeal-catch-up-pool-")));
  onTestFinished(() => rmSync(pool, { recursive: true, force: true }));
  return { main, other, poolDir: join(pool, "squeal-uid") };
}

export interface CatchUpSide {
  readonly root: string;
  readonly store: Store;
  readonly worktreeId: string;
  readonly runner: CatchUpRunner;
  readonly scheduler: Scheduler;
  /** Appends a line to each path, then hands the scheduler one batch of them as `trigger`. */
  edit(trigger: RevisionTrigger, ...paths: string[]): Promise<void>;
  /** Appends a line to each path, with no batch. */
  touch(...paths: string[]): void;
  /** Whether `path`'s checks are current, passing or failing. */
  current(path: string): boolean;
  /** Stops this side's heartbeat, as a killed daemon's (row 011-123). */
  stopBeat(): void;
  /** The scheduler's clock: `CatchUpOptions.now`, or the host's, plus what `advance` added. */
  now(): number;
  /** Moves the scheduler's clock `ms` ahead (row 011-153); on a virtual clock, firing its timers due. */
  advance(ms: number): void;
  /** Row 011-353: the virtual clock of `CatchUpOptions.clock`; `null` on the host's. */
  readonly clock: VirtualClock | null;
  /** Row 011-353: on a virtual clock, fires the timers due, then `Scheduler.rest()`. */
  rest(): Promise<Rest>;
  /** Row 011-378: the runner calls the scheduler has open, a remote lane's run included. */
  readonly calls: RunnerCalls;
  /** Row 011-378: the quiet point (`quiet-point.ts`): a rest with no runner call open. */
  quiet(options?: QuietOptions): Promise<Rest>;
}

/** A scheduler of the worktree at `root`, its daemon live in the store, over the repository's pool. */
export function catchUpSide(repo: CatchUpRepo, root: string, options: CatchUpOptions): CatchUpSide {
  const commonDir = join(repo.main, ".git");
  const opened = openStore(commonDir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
  const store: Store = opened;
  const worktreeId = worktreeIdFor(root);
  const daemon: DaemonRecord = {
    socketPath: `/tmp/squeal-catch-up-${worktreeId}.sock` as AbsolutePath,
    startedAt: Date.now() as EpochMs,
    heartbeatAt: Date.now() as EpochMs,
    heartbeatIntervalMs: 60_000,
    squealVersion: "0.0.0-test",
    ...(options.token === undefined ? {} : { token: options.token }),
  };
  const incarnation = daemonIncarnation(daemon);
  store.worktrees.upsert({
    id: worktreeId,
    root,
    commonDir,
    isMain: root === repo.main,
    registeredAt: Date.now(),
    daemon,
  });
  const beat = setInterval(() => store.worktrees.heartbeat(worktreeId, Date.now()), 12_000);
  const { now, advance, clock, scheduler: clocked } = harnessClock(options.clock, options.now);
  const { lane, tierWidth, besideBacklog, backlogSlot, cancels } = options;
  const runner = new CatchUpRunner(options.files, {
    ...(lane === undefined ? {} : { lane }),
    ...(tierWidth === undefined ? {} : { tierWidth }),
    ...(besideBacklog === undefined ? {} : { besideBacklog }),
    ...(backlogSlot === undefined ? {} : { backlogSlot }),
    ...(cancels === undefined ? {} : { cancels }),
  });
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...options.policy,
    runner: {
      ...DEFAULT_POLICY.runner,
      tierSize: options.tierSize ?? 4,
      backlogTierSize: options.backlogTierSize ?? 200,
      ...(options.timeoutMs === undefined ? {} : { timeoutMs: options.timeoutMs }),
    },
  };
  const calls = new RunnerCalls();
  const scheduler = createScheduler({
    root,
    worktreeId,
    store,
    runner: countCalls(options.wrapRunner?.(runner) ?? runner, calls),
    sink: new RecordingSink(store, worktreeId),
    policy,
    squealVersion: "0.0.0-test",
    runsDir: storePaths(commonDir).runsDir,
    head: () => readHead(root),
    // No live host CPU in the gate (row 011-182).
    // 64 CPUs on any machine: the ceiling, 48, stays above the slots, so they bind (row 011-404).
    capacity: { dir: repo.poolDir, hostSlots: options.hostSlots, host: null, cpus: 64 },
    ...(options.runnerPartMs === undefined ? {} : { runnerPartMs: options.runnerPartMs }),
    ...(options.resumesRest === undefined ? {} : { resumesRest: options.resumesRest }),
    ...(incarnation === null ? {} : { incarnation }),
    ...clocked,
    ...options.scheduler,
  });
  onTestFinished(async () => {
    clearInterval(beat);
    runner.release();
    await scheduler.close();
    store.close();
  });
  const hasher = createFsHasher(root, "sha1");
  let edits = 0;
  const rest = () => {
    clock?.advance(0);
    return scheduler.rest();
  };
  const touch = (...paths: string[]) => {
    edits += 1;
    for (const path of paths) appendFileSync(join(root, path), `// edit ${edits}\n`);
  };
  return {
    root,
    store,
    worktreeId,
    runner,
    scheduler,
    touch,
    async edit(trigger, ...paths) {
      touch(...paths);
      await scheduler.handleBatch({ trigger, paths: await statCandidates(paths, hasher) });
    },
    stopBeat: () => clearInterval(beat),
    now,
    advance,
    clock,
    rest,
    calls,
    quiet: (options) => quiet({ rest, calls, clock }, options),
    current: (path) => {
      const states = store.knownStates.list(worktreeId).filter((s) => s.check.testPath === path);
      return states.length > 0 && states.every((s) => s.validity === "current");
    },
  };
}

/** `count` test files `test/fNNN.test.ts` of `ms`, file i importing `sources[i % sources.length]`. */
export function testFiles(
  count: number,
  sources: readonly string[],
  ms: (i: number) => number,
  realMs: (i: number) => number = () => 0,
): CatchUpFile[] {
  return Array.from({ length: count }, (_, i) => ({
    path: `test/f${String(i).padStart(3, "0")}.test.ts`,
    ms: ms(i),
    realMs: realMs(i),
    imports: sources.length === 0 ? [] : [sources[i % sources.length] ?? ""],
  }));
}

/** `count` source paths `src/sNN.ts`. */
export const sources = (count: number, prefix = "s"): string[] =>
  Array.from({ length: count }, (_, i) => `src/${prefix}${String(i).padStart(2, "0")}.ts`);
