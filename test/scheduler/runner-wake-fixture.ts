import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import type { SchedulerContext } from "../../src/core/scheduler/context.js";
import { GroupTiers } from "../../src/core/scheduler/group-tiers.js";
import { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import { Ledger } from "../../src/core/scheduler/ledger.js";
import { Mutex } from "../../src/core/scheduler/mutex.js";
import type { NowRequest, Request } from "../../src/core/scheduler/request-intake-types.js";
import {
  type Dormancy,
  type GatedRunner,
  RunnerGate,
} from "../../src/core/scheduler/runner-gate.js";
import { RunnerWake, type RunnerWakeHost } from "../../src/core/scheduler/runner-wake.js";
import { RunnerWakeOpen } from "../../src/core/scheduler/runner-wake-open.js";
import type { SlowTier } from "../../src/core/scheduler/slow-tier.js";
import type { DirtyPaths } from "../../src/core/scheduler/wake-hint.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../../src/core/types/common.js";
import type { DormantListingCall } from "../../src/core/types/dormant-listing.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";
import { HARNESS_DAEMON } from "./store-wait.js";

/*
 * Row 011-459: fixture for the runner-wake table test. Real store and real
 * ledger over `catchUpRepo`, real `RunnerGate` over a scripted `Dormancy`,
 * and recorders for `RunnerWork`, `RequestIntake.take`, baseline and pump.
 */

export const TEST_A: TestFileRef = { project: "", path: "test/a.test.ts" };
export const TEST_B: TestFileRef = { project: "", path: "test/b.test.ts" };
export const SRC_CORE = "src/core.ts" as RelativePath;
export const DOC_README = "docs/readme.md" as RelativePath;

export const FIXTURE_FILES: readonly CatchUpFile[] = [
  { path: TEST_A.path, ms: 10, imports: [SRC_CORE] },
  { path: TEST_B.path, ms: 10, imports: ["src/other.ts"] },
];

export type WakeState =
  | "eager"
  | "deferred"
  | "deferred, baseline owed"
  | "deferred, work owed"
  | "deferred, runner stale"
  | "dormant"
  | "dormant, deferred by policy"
  | "dormant, listed"
  | "lease wait"
  | "unbound, not-run"
  | "install awaited"
  | "before start"
  | "closed";

export interface ScriptedDormancy {
  readonly dormancy: Dormancy;
  wakes: number;
  bound: boolean;
  waits: boolean;
  whyText: string | null;
  /** Optional hook called inside `dormancy.wake()` to mutate state during the remote walk. */
  onWake?: () => Promise<void> | void;
  bind(): void;
}

export function scriptedDormancy(
  options: { bound?: boolean; waits?: boolean; whyText?: string | null } = {},
): ScriptedDormancy {
  const state: ScriptedDormancy = {
    wakes: 0,
    bound: options.bound ?? true,
    waits: options.waits ?? false,
    whyText: options.whyText ?? null,
    bind() {
      state.bound = true;
      state.whyText = null;
    },
    dormancy: {
      dormant: () => !state.bound,
      wake: async () => {
        state.wakes += 1;
        await Promise.resolve();
        await state.onWake?.();
        if (state.whyText === null && !state.waits) state.bound = true;
      },
      waitsForLease: () => state.waits,
      settled: () => Promise.resolve(),
      why: () => state.whyText,
    },
  };
  return state;
}

export interface RecordedIntakeCall {
  readonly operation: string;
  readonly sync: boolean;
}

export interface WakeHarness {
  readonly wake: RunnerWake;
  readonly gate: RunnerGate;
  readonly remote: ScriptedDormancy;
  readonly store: Store;
  readonly context: SchedulerContext;
  readonly ledger: Ledger;
  readonly lock: Mutex;
  readonly groups: GroupTiers;
  readonly heldRunners: GatedRunner[];
  readonly intakeCalls: RecordedIntakeCall[];
  readonly events: string[];
  readonly backgroundErrors: Array<{ subject: string; error: unknown }>;
  baselineCalls: number;
  catchUpCalls: number;
  queueWakeCalls: number;
  pumpCalls: number;
  listingCalls: number;
  trackedStarts: number;
  workOwes: boolean;
  awaitingInstall: boolean;
  reinstalled: boolean;
  closed: boolean;
  started: boolean;
  headSha: string;
  installStamp: string;
  policy: Policy;
  dirty: DirtyPaths | null;
  dormantListing: DormantListingCall | undefined;
  /** Optional hook awaited inside `context.head()` before returning the current HEAD SHA. */
  onHead?: (() => Promise<void> | void) | undefined;
  /** Optional hook awaited inside `work.afterTier` before completing the catch-up wait. */
  onAfterTier?: () => Promise<void> | void;
  /** Awaits all tracked background tasks started by `RunnerWake`. */
  drainTracked(): Promise<void>;
  /** Clears recorded counters and traces after priming. */
  resetTraces(): void;
}

/** Real runner environments for `FIXTURE_FILES`, for dormant-listing tests that key files. */
export function fixtureEnvironments(): Promise<readonly RunnerEnvironment[]> {
  return new CatchUpRunner(FIXTURE_FILES).environment();
}

const DEFERRED_POLICY: Policy = {
  ...DEFAULT_POLICY,
  checks: [
    { name: "manual", runner: "vitest", at: "manual" },
    { name: "commit-tests", runner: "vitest", at: "commit" },
    { name: "stop-tests", runner: "vitest", at: "stop" },
    { name: "lint", lint: true, at: "manual" },
  ],
};

const EAGER_POLICY: Policy = {
  ...DEFAULT_POLICY,
  ...groupPolicy({
    checks: [
      { name: "unit", runner: "vitest", at: "edit" },
      { name: "commit-tests", runner: "vitest", at: "commit" },
      { name: "stop-tests", runner: "vitest", at: "stop" },
      { name: "lint", lint: true, at: "manual" },
    ],
  }),
};

/** Eager vitest (so policy does not defer keying overall) with deferred pytest, to observe `opens: "all"` vs `"none"`. */
export const PARTIAL_DEFERRED_POLICY: Policy = {
  ...DEFAULT_POLICY,
  ...groupPolicy({
    checks: [
      { name: "unit", runner: "vitest", at: "edit" },
      { name: "commit-tests", runner: "vitest", at: "commit" },
      { name: "stop-tests", runner: "vitest", at: "stop" },
      { name: "lint", lint: true, at: "manual" },
      { name: "py-manual", runner: "pytest", at: "manual" },
    ],
  }),
};

const POLICY_DEFERRED_STATES: ReadonlySet<WakeState> = new Set([
  "deferred",
  "deferred, baseline owed",
  "deferred, work owed",
  "deferred, runner stale",
  "dormant, deferred by policy",
]);

const REMOTE_STATES: ReadonlySet<WakeState> = new Set([
  "dormant",
  "dormant, deferred by policy",
  "dormant, listed",
  "lease wait",
  "unbound, not-run",
]);

const BASELINE_OWED_STATES: ReadonlySet<WakeState> = new Set([
  "deferred, baseline owed",
  "dormant",
  "dormant, deferred by policy",
  "dormant, listed",
  "lease wait",
  "unbound, not-run",
]);

function openFixtureStore(root: AbsolutePath, worktreeId: WorktreeId): Store {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-runner-wake-"))) as AbsolutePath;
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  const opened = openStore(dir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
  const store: Store = opened;
  onTestFinished(() => store.close());
  store.worktrees.upsert({
    id: worktreeId,
    root,
    commonDir: dir,
    isMain: true,
    registeredAt: Date.now(),
    daemon: {
      ...HARNESS_DAEMON,
      socketPath: "/tmp/squeal-runner-wake.sock",
      heartbeatAt: Date.now(),
      heartbeatIntervalMs: 600_000,
    },
  });
  return store;
}

function buildRemoteFor(state: WakeState): { remote: ScriptedDormancy; attached: boolean } {
  const attached = REMOTE_STATES.has(state);
  const whyText =
    state === "lease wait"
      ? "pool full (waiting for a lease)"
      : state === "unbound, not-run"
        ? "pool full"
        : null;
  const remote = scriptedDormancy({
    bound: !attached,
    waits: state === "lease wait",
    whyText,
  });
  return { remote, attached };
}

function buildContextAndLedger(
  root: AbsolutePath,
  worktreeId: WorktreeId,
  store: Store,
  getPolicy: () => Policy,
  readHead: () => Promise<{ head: string | null; dirty: boolean }>,
): { context: SchedulerContext; ledger: Ledger } {
  const hasher = createFsHasher(root, "sha1");
  const keys = new WorktreeKeys({
    root,
    worktreeId,
    store,
    hasher,
    objectFormat: "sha1",
    policy: getPolicy(),
    squealVersion: "0.0.0-test",
    onExtraFiles: () => {},
    note: () => {},
    ignored: async () => new Set(),
    now: () => Date.now(),
  });
  const context = {
    root,
    worktreeId,
    store,
    sink: createStateSink(store),
    get policy() {
      return getPolicy();
    },
    keys,
    hasher,
    head: readHead,
    now: () => Date.now(),
    note: () => {},
  } as unknown as SchedulerContext;
  const ledger = new Ledger(context);
  ledger.revision = { number: 1, head: "head-1", dirty: false };
  ledger.addFile(TEST_A);
  ledger.addFile(TEST_B);
  keys.setClosure({ testFile: TEST_A, paths: [TEST_A.path, SRC_CORE] }, true);
  keys.setClosure({ testFile: TEST_B, paths: [TEST_B.path, "src/other.ts"] }, true);
  return { context, ledger };
}

function buildWakeHost(
  harness: WakeHarness,
  gate: RunnerGate,
  tracked: Set<Promise<unknown>>,
  onPolicyRead: (policy: Policy) => void,
): RunnerWakeHost {
  return {
    lock: harness.lock,
    gate,
    work: {
      owes: () => harness.workOwes,
      catchUp: () => {
        harness.catchUpCalls += 1;
        harness.workOwes = false;
        harness.events.push("catchUp");
      },
      forgetOwed: () => {
        harness.workOwes = false;
        harness.events.push("forgetOwed");
        return { paths: new Set(), invalidations: [] };
      },
      queueWake: () => {
        harness.queueWakeCalls += 1;
        harness.events.push("queueWake");
      },
      afterTier: async (task, operation) => {
        harness.events.push(`afterTier:${operation}`);
        await harness.onAfterTier?.();
        return harness.lock.run(task, operation);
      },
    },
    intake: {
      take<A, P>(request: NowRequest<A> | Request<A, P>): A | Promise<A> {
        const sync = "now" in request.store;
        harness.intakeCalls.push({ operation: request.operation, sync });
        harness.events.push(`intake:${request.operation}`);
        return (sync ? (true as A) : Promise.resolve(undefined as A)) as A | Promise<A>;
      },
    },
    started: () => {
      if (!harness.started) throw new Error("squeal scheduler: not started");
      return { context: harness.context, ledger: harness.ledger };
    },
    context: () => (harness.started ? harness.context : null),
    ledger: () => (harness.started ? harness.ledger : null),
    closed: () => harness.closed,
    awaitingInstall: () => harness.awaitingInstall,
    reinstalled: () => harness.reinstalled,
    policy: () => {
      onPolicyRead(harness.policy);
      return harness.policy;
    },
    baseline: async (_context, _ledger, _extraChanges, ran) => {
      harness.baselineCalls += 1;
      harness.events.push("baseline");
      ran();
    },
    recovery: () =>
      ({
        operation: "taking a remote's recovery",
        runnerWake: { skip: "test recovery" },
        start: { closed: 0 },
        installWait: { atOnce: 0 },
        runnerWork: { skip: "test" },
        store: { skip: "test", covers: { skip: "test" }, apply: () => 0 },
        wake: { skip: "test" },
      }) as Request<number>,
    track: <T>(work: () => Promise<T>): Promise<T> => {
      // S1: start `work` synchronously, as real `Wakes.track` does (`src/core/scheduler/wakes.ts`).
      harness.trackedStarts += 1;
      let p: Promise<T>;
      try {
        p = work();
      } catch (error) {
        p = Promise.reject(error);
      }
      tracked.add(p);
      const done = () => {
        tracked.delete(p);
      };
      p.then(done, done);
      return p;
    },
    waitForCall: (call) => call,
    backgroundError: (subject, error) => {
      harness.backgroundErrors.push({ subject, error });
      harness.events.push(`error:${subject}`);
    },
    dormantListing: () => harness.dormantListing,
    installStamp: async () => harness.installStamp,
    log: (line) => harness.events.push(`log:${line}`),
    dirtyPaths: async () => harness.dirty,
    pump: () => {
      harness.pumpCalls += 1;
      harness.events.push("pump");
    },
  };
}

async function primeHarness(harness: WakeHarness, state: WakeState): Promise<void> {
  if (BASELINE_OWED_STATES.has(state)) {
    const { context, ledger } = harness;
    await harness.lock.run(
      () => harness.wake.inTurn({ kind: "start" }, { context, ledger }),
      "prime start",
    );
  }
  if (state === "deferred, runner stale") {
    harness.gate.missed("vitest");
  }
  if (state === "dormant, listed") {
    harness.dormantListing = async () => {
      harness.listingCalls += 1;
      return {
        testFiles: [TEST_A],
        environments: [],
        omitted: 0,
      };
    };
    harness.wake.ask({ kind: "started" });
    await harness.wake.listingSettled();
  }
  harness.resetTraces();
}

export async function createWakeHarness(state: WakeState): Promise<WakeHarness> {
  const repo = catchUpRepo(FIXTURE_FILES, [DOC_README]);
  const root = repo.main as AbsolutePath;
  const worktreeId = "wt-runner-wake" as WorktreeId;
  const store = openFixtureStore(root, worktreeId);
  const initialPolicy = POLICY_DEFERRED_STATES.has(state) ? DEFERRED_POLICY : EAGER_POLICY;
  let currentPolicy = initialPolicy;
  const gate = new RunnerGate(() => currentPolicy);
  const { remote, attached } = buildRemoteFor(state);
  if (attached) gate.attachRemote(remote);

  const heldRunners: GatedRunner[] = [];
  const origHold = gate.hold.bind(gate);
  gate.hold = (runners) => {
    const hold = origHold(runners);
    heldRunners.push(...hold.runners);
    return hold;
  };

  let headSha = "head-1";
  let onHead: (() => Promise<void> | void) | undefined;
  const { context, ledger } = buildContextAndLedger(
    root,
    worktreeId,
    store,
    () => currentPolicy,
    () => {
      const hook = onHead?.();
      if (hook !== undefined)
        return Promise.resolve(hook).then(() => ({ head: headSha, dirty: false }));
      return Promise.resolve({ head: headSha, dirty: false });
    },
  );
  const tracked = new Set<Promise<unknown>>();
  const stubLane = {
    request: () => {},
    preempt: () => {},
    narrow: { add: () => {} },
  } as unknown as SlowTier;

  const harness: WakeHarness = {
    wake: undefined as unknown as RunnerWake,
    gate,
    remote,
    store,
    context,
    ledger,
    lock: new Mutex(() => Date.now()),
    groups: new GroupTiers(() => stubLane),
    heldRunners,
    intakeCalls: [],
    events: [],
    backgroundErrors: [],
    baselineCalls: 0,
    catchUpCalls: 0,
    queueWakeCalls: 0,
    pumpCalls: 0,
    listingCalls: 0,
    trackedStarts: 0,
    workOwes: state === "deferred, work owed",
    awaitingInstall: state === "install awaited",
    reinstalled: false,
    closed: state === "closed",
    started: state !== "before start",
    get headSha() {
      return headSha;
    },
    set headSha(value: string) {
      headSha = value;
    },
    get onHead() {
      return onHead;
    },
    set onHead(value: (() => Promise<void> | void) | undefined) {
      onHead = value;
    },
    installStamp: "stamp-1",
    get policy() {
      return currentPolicy;
    },
    set policy(value: Policy) {
      currentPolicy = value;
    },
    dirty: { paths: [], added: [] },
    dormantListing: undefined,
    async drainTracked() {
      while (tracked.size > 0) await Promise.all([...tracked]);
    },
    resetTraces() {
      heldRunners.length = 0;
      harness.intakeCalls.length = 0;
      harness.events.length = 0;
      harness.backgroundErrors.length = 0;
      harness.baselineCalls = 0;
      harness.catchUpCalls = 0;
      harness.queueWakeCalls = 0;
      harness.pumpCalls = 0;
      harness.listingCalls = 0;
      harness.trackedStarts = 0;
      remote.wakes = 0;
    },
  };

  const host = buildWakeHost(harness, gate, tracked, (policy) => {
    currentPolicy = policy;
  });
  (harness as { wake: RunnerWake }).wake = new RunnerWake(host);
  await primeHarness(harness, state);
  return harness;
}

/**
 * S1 (row 011-460): constructs `RunnerWakeOpen` directly over a `"lease wait"`
 * host so tests can observe `leaseOwed` cleanup on `close()` without adding a
 * public method to `RunnerWake`.
 */
export async function createWakeOpen(
  state: WakeState,
): Promise<{ readonly open: RunnerWakeOpen; readonly harness: WakeHarness }> {
  const harness = await createWakeHarness(state);
  const tracked = new Set<Promise<unknown>>();
  const host = buildWakeHost(harness, harness.gate, tracked, () => {});
  const open = new RunnerWakeOpen(
    host,
    () => {},
    async () => {},
  );
  return { open, harness };
}
