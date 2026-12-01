import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import { EscapedChildren } from "../../../src/core/daemon/escaped.js";
import { RunRecord, runGroupsFile } from "../../../src/core/daemon/run-groups.js";
import { AtRunRequests } from "../../../src/core/daemon/run-groups-watch.js";
import type {
  AssemblyHost,
  AssemblyParts,
} from "../../../src/core/daemon/runner-assembly/assemble.js";
import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import type { EpochMs } from "../../../src/core/types/common.js";
import {
  DEFAULT_POLICY,
  type NodeTestProject,
  type Policy,
} from "../../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import type { Store } from "../../../src/core/types/store.js";
import type { VitestAdapterOptions } from "../../../src/runners/vitest/index.js";
import {
  createFixtureRepo,
  type FixtureOptions,
  type FixtureRepo,
  openTestStore,
} from "../helpers.js";

export const UNIT_NODE_TEST: NodeTestProject = {
  name: "unit",
  argv: [],
  env: {},
  include: ["node-tests/**/*.test.js"],
};

export interface FakeHostOptions {
  readonly repo?: FixtureOptions;
  readonly policy?: Policy | (() => Policy);
  readonly exiting?: () => boolean;
  readonly options?: Partial<AssemblyHost["options"]>;
  readonly now?: () => EpochMs;
  readonly log?: (line: string) => void;
  readonly note?: AssemblyHost["note"];
  readonly overrides?: Partial<AssemblyHost>;
}

export interface FakeHostHarness {
  readonly repo: FixtureRepo;
  readonly store: Store;
  readonly host: AssemblyHost;
  readonly logs: string[];
  readonly notes: { readonly text: string; readonly topic: string | undefined }[];
  readonly listingExit: AbortController;
}

/** Real fixture repository + real SQLite store behind an overridable `AssemblyHost`. */
export function createFakeHost(config: FakeHostOptions = {}): FakeHostHarness {
  const repo = createFixtureRepo(config.repo);
  const created = openStore(repo.commonDir, { create: true, busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(created)) throw new Error(`store: ${JSON.stringify(created)}`);
  created.close();
  const store = openTestStore(repo);
  onTestFinished(() => {
    store.close();
    repo.cleanup();
  });

  const scratch = {
    workDir: join(repo.runtimeDir, "work"),
    userDir: join(repo.runtimeDir, "user"),
    tempDir: join(repo.runtimeDir, "tmp"),
  };
  mkdirSync(scratch.workDir, { recursive: true });
  mkdirSync(scratch.userDir, { recursive: true });
  mkdirSync(scratch.tempDir, { recursive: true });

  const logs: string[] = [];
  const notes: { readonly text: string; readonly topic: string | undefined }[] = [];
  const listingExit = new AbortController();
  const configuredPolicy = config.policy;
  const readPolicy: () => Policy =
    typeof configuredPolicy === "function"
      ? configuredPolicy
      : () => configuredPolicy ?? DEFAULT_POLICY;

  const host: AssemblyHost = {
    opened: {
      root: repo.root,
      worktreeId: repo.worktreeId,
      store,
      commonDir: repo.commonDir,
      scratch,
    },
    options: {
      env: repo.env,
      ...config.options,
    },
    version: "0.0.0-test",
    policy: readPolicy,
    now: config.now ?? (() => 1_700_000_000_000),
    log: config.log ?? ((line) => logs.push(line)),
    note: config.note ?? ((text, _stopped, _exitOf, topic) => notes.push({ text, topic })),
    exiting: config.exiting ?? (() => false),
    listingExit: listingExit.signal,
    children: new EscapedChildren("test-assembly-token"),
    atRun: new AtRunRequests(),
    runGroups: new RunRecord(runGroupsFile(repo.commonDir, repo.root)),
    trackRuns: (runner) => runner,
    commit: null,
    coverage: () => null,
    scheduler: () => null,
    ...config.overrides,
  };

  return { repo, store, host, logs, notes, listingExit };
}

export interface FakeRemoteOptions {
  readonly dormant?: boolean;
  readonly onCreate?: (options: DaemonRemoteOptions) => void;
  readonly onWrap?: (spec: LaneSpec<RunnerAdapter>) => void;
  readonly onRelease?: () => Promise<void>;
  readonly forwardHere?: boolean;
}

export interface FakeRemoteHarness {
  readonly factory: NonNullable<AssemblyParts["remote"]>;
  readonly remote: DaemonRemote;
  readonly events: string[];
  readonly wrapped: LaneSpec<RunnerAdapter>[];
  readonly getLastOptions: () => DaemonRemoteOptions | null;
  readonly getCounts: () => {
    readonly create: number;
    readonly beginExit: number;
    readonly release: number;
    readonly sleep: number;
    readonly dormancyReads: number;
  };
  readonly setDormant: (value: boolean) => void;
}

/** Recording fake `DaemonRemote` (`dormancy`, `wrap`, `sleepRemote`, `beginExit`, `release`). */
export function createFakeRemote(config: FakeRemoteOptions = {}): FakeRemoteHarness {
  let isDormant = config.dormant ?? false;
  let createCount = 0;
  let beginExitCount = 0;
  let releaseCount = 0;
  let sleepCount = 0;
  let dormancyReads = 0;
  let lastOptions: DaemonRemoteOptions | null = null;
  const events: string[] = [];
  const wrapped: LaneSpec<RunnerAdapter>[] = [];

  const dormancy: DaemonRemote["dormancy"] = {
    dormant: () => isDormant,
    wake: () => {
      isDormant = false;
    },
    waitsForLease: () => false,
    settled: async () => {},
    why: () => null,
    keptEagerBy: () => null,
  };

  const remote: DaemonRemote = {
    get dormancy() {
      dormancyReads += 1;
      events.push("dormancy");
      return dormancy;
    },
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => {
      events.push(`wrap:${spec.runner}`);
      wrapped.push(spec);
      config.onWrap?.(spec);
      return (config.forwardHere && spec.here !== undefined ? spec.here : spec.local) as R;
    },
    sleepRemote: async () => {
      sleepCount += 1;
      events.push("sleepRemote");
      return { kind: "none", reason: "fake remote" };
    },
    beginExit: () => {
      beginExitCount += 1;
      events.push("beginExit");
    },
    release: () => {
      releaseCount += 1;
      events.push("release");
      return config.onRelease ? config.onRelease() : Promise.resolve();
    },
  };

  const factory: NonNullable<AssemblyParts["remote"]> = (options) => {
    createCount += 1;
    lastOptions = options;
    events.push("create");
    config.onCreate?.(options);
    return remote;
  };

  return {
    factory,
    remote,
    events,
    wrapped,
    getLastOptions: () => lastOptions,
    getCounts: () => ({
      create: createCount,
      beginExit: beginExitCount,
      release: releaseCount,
      sleep: sleepCount,
      dormancyReads,
    }),
    setDormant: (value) => {
      isDormant = value;
    },
  };
}

export interface FakeVitestHarness {
  readonly create: NonNullable<AssemblyParts["vitest"]>;
  readonly calls: VitestAdapterOptions[];
  readonly started: Promise<void>;
  readonly release: () => void;
  readonly setFailure: (error: Error | null) => void;
}

/** Fake in-process Vitest factory whose creation a test can hold until `release()` or fail on demand. */
export function createFakeVitest(
  options: { readonly hold?: boolean; readonly projects?: readonly string[] } = {},
): FakeVitestHarness {
  const calls: VitestAdapterOptions[] = [];
  let failure: Error | null = null;
  let markStarted = () => {};
  const started = new Promise<void>((resolve) => {
    markStarted = resolve;
  });
  let releaseCreate = () => {};
  const gate = options.hold
    ? new Promise<void>((resolve) => {
        releaseCreate = resolve;
      })
    : Promise.resolve();

  const create: NonNullable<AssemblyParts["vitest"]> = async (adapterOptions) => {
    calls.push(adapterOptions);
    markStarted();
    await gate;
    if (failure !== null) throw failure;
    const environments = (options.projects ?? []).map((project) => ({
      project,
      runnerName: "vitest",
      runnerVersion: "0.0.0-test",
      adapterVersion: "0.0.0-test",
      resolvedConfig: "{}",
      files: [],
    }));
    return {
      name: "vitest",
      adapterVersion: "0.0.0-test",
      traits: NO_TRAITS,
      invalidate: async () => ({ recreatedProjects: [] }),
      affected: async () => ({ direct: [], transitive: [] }),
      closure: async (testFile) => ({ testFile, paths: [] }),
      enumerate: async () => [],
      testFiles: async () => [],
      environment: async () => environments,
      run: async () => ({
        end: "completed",
        durationMs: 0,
        results: [],
        completedFiles: [],
        fileErrors: [],
        failure: null,
      }),
      close: async () => {},
    };
  };

  return {
    create,
    calls,
    started,
    release: () => releaseCreate(),
    setFailure: (error) => {
      failure = error;
    },
  };
}
