import { describe, expect, it } from "vitest";
import { healsOnRecovery } from "../../src/core/not-run.js";
import { askRetry } from "../../src/core/retry/records.js";
import { remoteDormancy } from "../../src/core/runner-host/remote/dormant.js";
import { fullSuiteRequest } from "../../src/core/scheduler/checkpoint-requests.js";
import type { SchedulerContext } from "../../src/core/scheduler/context.js";
import { importRequest, observedRequest } from "../../src/core/scheduler/imports-waiting.js";
import type { Ledger } from "../../src/core/scheduler/ledger.js";
import { narrowRequest } from "../../src/core/scheduler/narrow-run.js";
import { blockedRequest, outageRecoveryRequest } from "../../src/core/scheduler/outage-recovery.js";
import { BacklogQuiet } from "../../src/core/scheduler/quiet.js";
import { RemoteUnbound } from "../../src/core/scheduler/remote-unbound.js";
import {
  focusRequest,
  groupRequest,
  promoteRequest,
} from "../../src/core/scheduler/request-intake-requests.js";
import type { NowRequest, Request } from "../../src/core/scheduler/request-intake-types.js";
import { retryRequest } from "../../src/core/scheduler/retries.js";
import { ALL_RUNNERS, type GatedRunner, RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { Asker, Turn, TurnAsker } from "../../src/core/scheduler/runner-wake.js";
import {
  type AskerKind,
  RULES,
  type WakeRule,
} from "../../src/core/scheduler/runner-wake-rules.js";
import { WarmUp } from "../../src/core/scheduler/warm-up.js";
import type { CommitSha, EpochMs, RelativePath, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { FileChange } from "../../src/core/types/revision.js";
import {
  createWakeHarness,
  createWakeOpen,
  DOC_README,
  fixtureEnvironments,
  PARTIAL_DEFERRED_POLICY,
  SRC_CORE,
  TEST_A,
  TEST_B,
  type WakeHarness,
  type WakeState,
} from "./runner-wake-fixture.js";

/*
 * Row 011-459: runner-wake table test (`research/runner-wake.md`, "Tests").
 * Pins today's behaviour for every asker and state that differ, keeping and
 * naming the ten disagreements K1 to K10. The non-request keys derive from
 * `Asker["kind"]` and `TurnAsker["kind"]` (N2), so a new module asker kind
 * fails typecheck here without rows.
 */

type RequestAsker =
  | "run --all"
  | "run <group>"
  | "run <group> (lint)"
  | "run <group> <path>"
  | "retry"
  | "import-retry"
  | "promote"
  | "promote (no file)"
  | "focus"
  | "focus (no file)"
  | "import"
  | "refreshObserved"
  | "requeueUnknown";

/** Derives table keys from a module union, splitting `Split` into variant labels (N2). */
type WithVariants<
  Base extends string,
  Split extends Base,
  Variants extends `${Split} (${string})`,
> = Exclude<Base, Split> | Variants;

type TurnAskerKey = WithVariants<
  TurnAsker["kind"],
  "revision",
  "revision (code)" | "revision (doc)"
>;

type OutsideAskerKey = WithVariants<
  Asker["kind"],
  "named-wait",
  "named-wait (resolved)" | "named-wait (unresolved)" | "named-wait (doc)" | "named-wait (snapshot)"
>;

type EventAsker = "lease-bind" | "listing-applied";
type NonRequestAsker = TurnAskerKey | OutsideAskerKey | EventAsker;
type AskerName = RequestAsker | NonRequestAsker;

type CatchUpKind = "baseline" | "owed work" | "recheck" | null;
type WhenKind = "this turn" | "awaited" | "after the turn";
type AnswerKind = "taken" | "taken after" | "at once" | `refused: ${string}`;

interface Row {
  readonly rule: string;
  readonly asker: AskerName;
  readonly state: WakeState;
  readonly opens: readonly GatedRunner[];
  readonly remoteWakes: number;
  readonly catchUp: CatchUpKind;
  readonly when: WhenKind;
  readonly owed: readonly string[];
  readonly answer: AnswerKind;
  /** Optional state preparation after the fixture's base state is set up. */
  readonly setup?: (h: WakeHarness) => Promise<void> | void;
  /** Optional read-only assertion on the asker's immediate effects (before `observeOwed`). */
  readonly check?: (h: WakeHarness) => Promise<void> | void;
  /** Optional follow-up action and assertion after `observeOwed` (e.g. lease bind replay). */
  readonly after?: (h: WakeHarness) => Promise<void> | void;
}

const CODE_CHANGE: FileChange = { path: SRC_CORE, oldHash: "a", newHash: "b" };
const DOC_CHANGE: FileChange = { path: DOC_README, oldHash: "a", newHash: "b" };
const UNRESOLVED_PATH = "src/brand-new.ts" as RelativePath;
const FAKE_KEY = "a".repeat(64) as CheckKey;
const OTHER_WORKTREE = "wt-other" as WorktreeId;
const FAKE_SHA = "0".repeat(40) as CommitSha;

interface HoldObservation {
  calls: number;
  readonly shutDuring: boolean[];
  readonly intakesDuring: number[];
}

const holdObservations = new WeakMap<WakeHarness, HoldObservation>();
const competingRequests = new WeakMap<WakeHarness, Promise<unknown>>();

/** Real outage recovery callback passed as `first` on `retry` / `import-retry` (as `scheduler.ts`). */
function retryRecovery(context: SchedulerContext, ledger: Ledger): Request<number> | null {
  return blockedRequest(context.store, ledger, healsOnRecovery)
    ? outageRecoveryRequest(healsOnRecovery, () => {})
    : null;
}

/** Sets up `TEST_A` blocked by a remote outage with a pending retry at `FAKE_KEY`. */
function setupBlockedOutageRetry(h: WakeHarness): void {
  const file = h.ledger.file(TEST_A);
  if (file === undefined) throw new Error("fixture missing TEST_A");
  file.key = FAKE_KEY;
  file.blocked = "remote box unreachable";
  file.blockedNotRun = { kind: "remote-unreachable", remote: "box" };
  askRetry(h.store, {
    testFile: TEST_A,
    key: FAKE_KEY,
    session: "s1",
    reason: "environment",
    at: 1,
    worktreeId: h.context.worktreeId,
  });
}

/** Stores `TEST_A`'s closure and configures a listing with real runner environments. */
async function setupKeyedDormantListing(h: WakeHarness): Promise<CheckKey> {
  const environments = await fixtureEnvironments();
  h.store.testFiles.put({
    testFile: TEST_A,
    closure: {
      testFile: TEST_A,
      paths: [TEST_A.path, SRC_CORE],
      complete: false,
      method: "static imports plus declared inputs",
    },
    updatedAt: 1 as EpochMs,
    updatedBy: OTHER_WORKTREE,
  });
  await h.context.keys.setEnvironments(environments);
  h.context.keys.setClosure({ testFile: TEST_A, paths: [TEST_A.path, SRC_CORE] }, true);
  await h.context.keys.trackUntracked();
  const key = h.context.keys.index.key(TEST_A);
  if (key === null) throw new Error("expected a real key for TEST_A");
  h.dormantListing = async () => {
    h.listingCalls += 1;
    return { testFiles: [TEST_A], environments, omitted: 0 };
  };
  return key;
}

/** Records a stored failure for `TEST_A` at `key` from another worktree (D28.4). */
function putStoredFailure(h: WakeHarness, key: CheckKey): void {
  h.store.results.putMany([
    {
      check: { kind: "test", project: "", testPath: TEST_A.path, fullName: "fails" },
      key,
      outcome: "fail",
      durationMs: 1,
      location: null,
      fingerprint: "Error: boom",
      summary: "Error: boom",
      errors: [],
      provenance: {
        worktreeId: OTHER_WORKTREE,
        revision: 1,
        commit: FAKE_SHA,
        dirty: false,
        runId: "run-other-1",
        recordedAt: 1 as EpochMs,
      },
    },
  ]);
}

function askRequest(h: WakeHarness, asker: AskerName): Promise<unknown> | boolean | null {
  switch (asker) {
    case "run --all":
      return h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() }));
    case "run <group>":
      return h.wake.take(groupRequest("manual", h.groups, undefined));
    case "run <group> (lint)":
      return h.wake.take(groupRequest("lint", h.groups, undefined));
    case "run <group> <path>":
      return h.wake.take(narrowRequest("manual", [TEST_A.path], h.groups));
    case "retry":
      return h.wake.take(retryRequest({ first: retryRecovery }));
    case "import-retry":
      return h.wake.take(retryRequest({ first: retryRecovery, importRetries: true }));
    case "promote":
      return h.wake.take(promoteRequest([TEST_A], 10_000));
    case "promote (no file)":
      return h.wake.take(promoteRequest([], 10_000));
    case "focus":
      return h.wake.take(focusRequest([TEST_A], ["runs"], 10_000));
    case "focus (no file)":
      return h.wake.take(focusRequest([], ["runs"], 10_000));
    case "import":
      return h.wake.take(importRequest([], [], () => {}, !h.wake.facts().deferred));
    case "refreshObserved":
      return h.wake.take(observedRequest(() => {}));
    case "requeueUnknown":
      return h.wake.take(
        outageRecoveryRequest(
          () => true,
          () => {},
        ),
      );
    default:
      return null;
  }
}

async function runAsker(
  h: WakeHarness,
  asker: AskerName,
): Promise<{ when: WhenKind; answer: AnswerKind }> {
  if (asker === "refreshObserved") {
    h.wake.take(observedRequest(() => {}));
    return { when: "this turn", answer: "taken" };
  }
  const req = askRequest(h, asker);
  if (req !== null && typeof req !== "boolean") {
    const takenSync = h.intakeCalls.length > 0;
    try {
      await req;
    } catch (error) {
      if (error instanceof RemoteUnbound) {
        return { when: "awaited", answer: `refused: ${error.message}` };
      }
      throw error;
    }
    if (h.intakeCalls.length === 0) return { when: "this turn", answer: "at once" };
    return {
      when: takenSync ? "this turn" : "awaited",
      answer: takenSync ? "taken" : "taken after",
    };
  }
  return runNonRequestAsker(h, asker as NonRequestAsker);
}

function lockWorkCount(h: WakeHarness): number {
  return h.baselineCalls + h.catchUpCalls + h.queueWakeCalls + h.pumpCalls;
}

/**
 * S1: runs an `inTurn` asker while holding the real fixture `Mutex` so
 * `"this turn"`, `"awaited"` and `"after the turn"` are observed directly
 * across the mutex boundary, not inferred from counters.
 */
async function runInTurn(
  h: WakeHarness,
  expectedReturn: "promise" | "promise-or-null" | "void",
  call: (turn: Turn) => Promise<void> | null | void,
): Promise<{ when: WhenKind; answer: AnswerKind; returned: Promise<void> | null | undefined }> {
  let returned: Promise<void> | null | undefined;
  let workBefore = 0;
  let workBeforeRelease = 0;
  let wakesBefore = 0;
  let trackedDuringTurn = 0;

  await h.lock.run(async () => {
    const turn: Turn = { context: h.context, ledger: h.ledger };
    workBefore = lockWorkCount(h);
    wakesBefore = h.remote.wakes;
    const raw = call(turn);
    returned = raw === undefined ? undefined : raw;

    if (expectedReturn === "void") {
      expect(returned, "void inTurn asker must return undefined").toBeUndefined();
    } else if (expectedReturn === "promise") {
      expect(returned, "start inTurn asker must return a Promise").toBeInstanceOf(Promise);
    } else if (returned !== null) {
      expect(returned, "head-move inTurn asker returns Promise or null").toBeInstanceOf(Promise);
    }

    if (returned !== undefined && returned !== null) {
      await returned;
    }

    // Yield microtasks while still holding the mutex: after-turn work must wait on `h.lock`.
    await Promise.resolve();
    await Promise.resolve();
    h.events.push("turn:before-release");
    workBeforeRelease = lockWorkCount(h);
    trackedDuringTurn = h.trackedStarts;
  }, "test inTurn");

  await h.drainTracked();
  const workAfterDrain = lockWorkCount(h);

  const ranInTurn = workBeforeRelease > workBefore;
  const ranAfterTurn =
    !ranInTurn &&
    trackedDuringTurn > 0 &&
    (workAfterDrain > workBeforeRelease || h.remote.wakes > wakesBefore);

  let when: WhenKind;
  if (returned !== undefined && returned !== null) {
    when = ranInTurn ? "awaited" : ranAfterTurn ? "after the turn" : "this turn";
  } else {
    when = ranAfterTurn ? "after the turn" : "this turn";
  }
  return { when, answer: "at once", returned };
}

const NON_REQUEST_HANDLERS: Readonly<
  Record<NonRequestAsker, (h: WakeHarness) => Promise<{ when: WhenKind; answer: AnswerKind }>>
> = {
  start: (h) => runInTurn(h, "promise", (turn) => h.wake.inTurn({ kind: "start" }, turn)),
  "retry-taken": (h) =>
    runInTurn(h, "void", (turn) => h.wake.inTurn({ kind: "retry-taken" }, turn)),
  "head-move": (h) =>
    runInTurn(h, "promise-or-null", (turn) => h.wake.inTurn({ kind: "head-move" }, turn)),
  "revision (code)": (h) =>
    runInTurn(h, "void", (turn) =>
      h.wake.inTurn({ kind: "revision", changes: [CODE_CHANGE] }, turn),
    ),
  "revision (doc)": (h) =>
    runInTurn(h, "void", (turn) =>
      h.wake.inTurn({ kind: "revision", changes: [DOC_CHANGE] }, turn),
    ),
  "commit-ask": (h) =>
    runInTurn(h, "void", (turn) =>
      h.wake.inTurn({ kind: "commit-ask", group: "commit-tests" }, turn),
    ),
  started: async (h) => {
    const trackedBefore = h.trackedStarts;
    const workBefore = lockWorkCount(h);
    const opening = h.wake.ask({ kind: "started" });
    expect(opening).toBeNull();
    const syncWork = lockWorkCount(h) > workBefore;
    const startedTracked = h.trackedStarts > trackedBefore;
    await h.drainTracked();
    return {
      when: !syncWork && startedTracked ? "after the turn" : "this turn",
      answer: "at once",
    };
  },
  stop: async (h) => {
    const opening = h.wake.ask({ kind: "stop" });
    if (opening === null) return { when: "this turn", answer: "at once" };
    await opening;
    return { when: "awaited", answer: "taken after" };
  },
  "named-wait (resolved)": (h) => runNamedWait(h, [SRC_CORE], "wait"),
  "named-wait (unresolved)": (h) => runNamedWait(h, [UNRESOLVED_PATH], "wait"),
  "named-wait (doc)": (h) => runNamedWait(h, [DOC_README], "wait"),
  "named-wait (snapshot)": (h) => runNamedWait(h, [SRC_CORE], "snapshot"),
  "commit-wake": async (h) => {
    const opening = h.wake.ask({ kind: "commit-wake" });
    if (opening === null) return { when: "this turn", answer: "at once" };
    await opening;
    return { when: "awaited", answer: "at once" };
  },
  "lease-bind": async (h) => {
    const trackedBefore = h.trackedStarts;
    h.gate.remoteBound();
    const startedTracked = h.trackedStarts > trackedBefore;
    await h.drainTracked();
    return {
      when: startedTracked ? "after the turn" : "this turn",
      answer: h.intakeCalls.length > 0 ? "taken after" : "at once",
    };
  },
  "listing-applied": async (h) => {
    const trackedBefore = h.trackedStarts;
    h.wake.ask({ kind: "started" });
    const startedTracked = h.trackedStarts > trackedBefore;
    await h.wake.listingSettled();
    await h.drainTracked();
    return { when: startedTracked ? "after the turn" : "this turn", answer: "at once" };
  },
};

async function runNamedWait(
  h: WakeHarness,
  paths: readonly RelativePath[],
  read: "wait" | "snapshot",
): Promise<{ when: WhenKind; answer: AnswerKind }> {
  const opening = h.wake.ask({ kind: "named-wait", paths, read });
  if (opening === null) return { when: "this turn", answer: "at once" };
  await opening;
  return { when: "awaited", answer: "taken after" };
}

function runNonRequestAsker(
  h: WakeHarness,
  asker: NonRequestAsker,
): Promise<{ when: WhenKind; answer: AnswerKind }> {
  return NON_REQUEST_HANDLERS[asker](h);
}

function summarizeCatchUp(h: WakeHarness): CatchUpKind {
  if (h.baselineCalls > 0) return "baseline";
  if (h.queueWakeCalls > 0) return "recheck";
  if (h.catchUpCalls > 0) return "owed work";
  return null;
}

/**
 * Observes remaining debt through the module interface (`facts()` while the
 * remote is still dormant; otherwise a second `take(fullSuiteRequest)`), with
 * no inference that a baseline call discharged the debt (B1).
 */
async function observeOwed(
  h: WakeHarness,
): Promise<{ readonly owed: string[]; readonly secondRequestSameTurn: boolean | null }> {
  const owed: string[] = [];
  const workStillOwed = h.workOwes;
  let secondRequestSameTurn: boolean | null = null;

  if (h.gate.remoteDormant()) {
    if (h.wake.facts().holdsTiers) owed.push("baseline");
  } else {
    const baselinesBefore = h.baselineCalls;
    const intakesBefore = h.intakeCalls.length;
    const probe = h.wake.take(
      fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() }),
    );
    secondRequestSameTurn = h.intakeCalls.length > intakesBefore;
    await probe;
    if (h.baselineCalls > baselinesBefore) owed.push("baseline");
  }

  if (workStillOwed) owed.push("runner work");
  return { owed, secondRequestSameTurn };
}

const BY_ASKER: Record<AskerName, readonly Row[]> = {
  "run --all": [
    {
      rule: "eager-request-same-turn",
      asker: "run --all",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
    },
    {
      rule: "K1: deferred baseline owed runs baseline, pumps, waits afterTier, then takes",
      asker: "run --all",
      state: "deferred, baseline owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      check: (h) => {
        expect(h.pumpCalls, "K1: wakeKeying calls pump itself").toBe(1);
        expect(h.events).toEqual([
          "forgetOwed",
          "baseline",
          "pump",
          "afterTier:waiting for an opened runner's catch-up",
          "intake:taking a squeal run --all request",
        ]);
      },
    },
    {
      rule: "wake-hold-stays-open-until-after-tier-catch-up-applies",
      asker: "run --all",
      state: "deferred, baseline owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        // S3: record observations inside onAfterTier and assert outside the swallowed callback.
        const obs: HoldObservation = { calls: 0, shutDuring: [], intakesDuring: [] };
        holdObservations.set(h, obs);
        h.onAfterTier = async () => {
          obs.calls += 1;
          obs.shutDuring.push(h.gate.shut("vitest"));
          obs.intakesDuring.push(h.intakeCalls.length);
          await Promise.resolve();
          obs.shutDuring.push(h.gate.shut("vitest"));
          obs.intakesDuring.push(h.intakeCalls.length);
        };
      },
      check: (h) => {
        const obs = holdObservations.get(h);
        expect(obs?.calls, "afterTier callback ran once").toBe(1);
        expect(obs?.shutDuring, "vitest stays held open across afterTier").toEqual([false, false]);
        expect(obs?.intakesDuring, "request not taken before afterTier completes").toEqual([0, 0]);
        expect(h.gate.shut("vitest"), "hold released once catch-up applied").toBe(true);
      },
    },
    {
      rule: "deferred-work-owed-catch-up",
      asker: "run --all",
      state: "deferred, work owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "owed work",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
    {
      rule: "deferred-runner-stale-recheck",
      asker: "run --all",
      state: "deferred, runner stale",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "recheck",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
    {
      rule: "dormant-run-all-wakes-and-runs-baseline",
      asker: "run --all",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
    {
      rule: "close-during-remote-walk-skips-hold-and-catch-up",
      asker: "run --all",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: null,
      when: "awaited",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        h.remote.onWake = () => {
          h.closed = true;
        };
      },
    },
    {
      rule: "lease-wait-refuses-and-owes-run-all",
      asker: "run --all",
      state: "lease wait",
      opens: [],
      remoteWakes: 1,
      catchUp: null,
      when: "awaited",
      owed: ["baseline"],
      answer:
        "refused: remote pool full (waiting for a lease); the request runs once a lease is claimed",
      after: async (h) => {
        // Replaying once bound proves the request was owed under "run-all".
        h.remote.bind();
        h.gate.remoteBound();
        await h.drainTracked();
        expect(h.intakeCalls.map((c) => c.operation)).toContain(
          "taking a squeal run --all request",
        );
      },
    },
    {
      rule: "unbound-not-run-refuses-without-owing",
      asker: "run --all",
      state: "unbound, not-run",
      opens: [],
      remoteWakes: 1,
      catchUp: null,
      when: "awaited",
      owed: ["baseline"],
      answer: "refused: remote pool full",
    },
    {
      rule: "install-awaited-skips-catch-up-and-takes",
      asker: "run --all",
      state: "install awaited",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
    },
    {
      rule: "before-start-passes-to-intake",
      asker: "run --all",
      state: "before start",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
    },
    {
      rule: "K9 (011-460): closed passes to intake without opening; close clears owed requests",
      asker: "run --all",
      state: "closed",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
    },
  ],
  "run <group>": [
    {
      rule: "deferred-group-opens-its-runner-only",
      asker: "run <group>",
      state: "deferred, runner stale",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "recheck",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
    {
      rule: "deferred-nothing-owed-same-turn",
      asker: "run <group>",
      state: "deferred",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
    },
  ],
  "run <group> (lint)": [
    {
      rule: "K8: lint group request runs owed baseline despite naming no runner",
      asker: "run <group> (lint)",
      state: "deferred, baseline owed",
      opens: [],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
  ],
  "run <group> <path>": [
    {
      rule: "K7: narrow run owed key holds its path list",
      asker: "run <group> <path>",
      state: "lease wait",
      opens: [],
      remoteWakes: 1,
      catchUp: null,
      when: "awaited",
      owed: ["baseline"],
      answer:
        "refused: remote pool full (waiting for a lease); the request runs once a lease is claimed",
      after: async (h) => {
        // A second narrow run with a different path list gets its own owed key, so both replay on bind.
        await expect(h.wake.take(narrowRequest("manual", [TEST_B.path], h.groups))).rejects.toThrow(
          RemoteUnbound,
        );
        h.remote.bind();
        h.gate.remoteBound();
        await h.drainTracked();
        const narrowTakes = h.intakeCalls.filter(
          (c) => c.operation === "taking a squeal run manual <path>... request",
        );
        expect(narrowTakes).toHaveLength(2);
      },
    },
  ],
  retry: [
    {
      rule: "retry-wakes-dormant-remote-and-runs-baseline",
      asker: "retry",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual(["taking squeal retry requests"]);
      },
    },
    {
      rule: "retry-with-blocked-outage-takes-recovery-before-retry",
      asker: "retry",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        setupBlockedOutageRetry(h);
      },
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual([
          "taking a remote's recovery",
          "taking squeal retry requests",
        ]);
        expect(h.events).toEqual([
          "forgetOwed",
          "baseline",
          "pump",
          "intake:taking a remote's recovery",
          "intake:taking squeal retry requests",
        ]);
      },
    },
  ],
  "import-retry": [
    {
      rule: "import-retry-deferred-with-no-owed-retry-answers-at-once",
      asker: "import-retry",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
    {
      rule: "import-retry-deferred-with-owed-retry-wakes-and-takes",
      asker: "import-retry",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        askRetry(h.store, {
          testFile: TEST_A,
          key: FAKE_KEY,
          session: "s1",
          reason: "environment",
          at: 1,
          worktreeId: h.context.worktreeId,
        });
      },
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual(["taking squeal retry requests"]);
      },
    },
    {
      rule: "import-retry-deferred-with-blocked-outage-takes-recovery-before-retry",
      asker: "import-retry",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        setupBlockedOutageRetry(h);
      },
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual([
          "taking a remote's recovery",
          "taking squeal retry requests",
        ]);
      },
    },
    {
      rule: "import-retry-eager-takes-even-with-no-owed-retry",
      asker: "import-retry",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "taken",
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual(["taking squeal retry requests"]);
      },
    },
  ],
  promote: [
    {
      rule: "promote-with-files-refused-never-owed-under-lease-wait",
      asker: "promote",
      state: "lease wait",
      opens: [],
      remoteWakes: 1,
      catchUp: null,
      when: "awaited",
      owed: ["baseline"],
      answer:
        "refused: remote pool full (waiting for a lease); nothing runs until a lease is claimed",
      after: async (h) => {
        h.remote.bind();
        h.gate.remoteBound();
        await h.drainTracked();
        expect(
          h.intakeCalls.filter((c) => c.operation === "promoting the test files of a named wait"),
        ).toHaveLength(0);
      },
    },
  ],
  "promote (no file)": [
    {
      rule: "promote-empty-skips-wake-even-when-dormant",
      asker: "promote (no file)",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "taken",
    },
  ],
  focus: [
    {
      rule: "focus-with-files-opens-deferred-runner",
      asker: "focus",
      state: "deferred, runner stale",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "recheck",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
  ],
  "focus (no file)": [
    {
      rule: "focus-empty-skips-wake-even-when-dormant",
      asker: "focus (no file)",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "taken",
    },
  ],
  import: [
    {
      rule: "import-skips-wake-while-dormant",
      asker: "import",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "taken",
    },
  ],
  refreshObserved: [
    {
      rule: "refreshObserved-synchronous-skips-wake",
      asker: "refreshObserved",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "taken",
    },
  ],
  requeueUnknown: [
    {
      rule: "requeueUnknown-skips-wake",
      asker: "requeueUnknown",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "taken",
    },
  ],
  start: [
    {
      rule: "start-eager-runs-baseline-inline",
      asker: "start",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "at once",
    },
    {
      rule: "K10: start at install end defers baseline and never launches dormant listing",
      asker: "start",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.listingCalls).toBe(0);
      },
    },
    {
      rule: "start-dormant-owed-opens-all-after-turn",
      asker: "start",
      state: "dormant",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
        h.dirty = { paths: [SRC_CORE], added: [] };
      },
    },
  ],
  "retry-taken": [
    {
      rule: "retry-taken-wakes-dormant-remote",
      asker: "retry-taken",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
    },
    {
      rule: "retry-taken-dormant-partial-deferred-opens-all-after-turn",
      asker: "retry-taken",
      state: "dormant",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
      },
    },
    {
      rule: "retry-taken-dormant-deferred-by-policy-stays-dormant",
      asker: "retry-taken",
      state: "dormant, deferred by policy",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
  ],
  "head-move": [
    {
      rule: "K2: head-move runs owed baseline inline without pump or recheck",
      asker: "head-move",
      state: "deferred, baseline owed",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.headSha = "head-2";
      },
      check: (h) => {
        expect(h.pumpCalls, "K2: head-move does not pump").toBe(0);
        expect(h.queueWakeCalls, "K2: head-move queues no recheck").toBe(0);
      },
    },
    {
      rule: "head-move-with-no-baseline-owed-returns-null-synchronously",
      asker: "head-move",
      state: "deferred",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "at once",
      check: (h) => {
        const direct = h.wake.inTurn(
          { kind: "head-move" },
          { context: h.context, ledger: h.ledger },
        );
        expect(direct).toBeNull();
      },
    },
    {
      rule: "S2: head-move unchanged HEAD keeps lock until release before competing request runs baseline",
      asker: "head-move",
      state: "deferred, baseline owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "this turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        // HEAD stays "head-1"; a competing request arrives while context.head() is pending.
        h.onHead = () => {
          h.events.push("head:resolving");
          competingRequests.set(
            h,
            h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() })),
          );
        };
      },
      check: async (h) => {
        await competingRequests.get(h);
        expect(h.baselineCalls, "only the competing request ran the baseline").toBe(1);
        expect(h.events.indexOf("turn:before-release")).toBeGreaterThan(-1);
        expect(
          h.events.indexOf("baseline"),
          "competing request acquires lock and runs baseline only after pass releases lock",
        ).toBeGreaterThan(h.events.indexOf("turn:before-release"));
        expect(h.events.indexOf("intake:taking a squeal run --all request")).toBeGreaterThan(
          h.events.indexOf("baseline"),
        );
      },
    },
    {
      rule: "S2: head-move moved HEAD runs baseline in turn before competing request acquires lock",
      asker: "head-move",
      state: "deferred, baseline owed",
      opens: ["vitest", "nodeTest", "pytest", "vitest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.headSha = "head-2";
        h.onHead = () => {
          h.events.push("head:resolving");
          competingRequests.set(
            h,
            h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() })),
          );
        };
      },
      check: async (h) => {
        await competingRequests.get(h);
        expect(h.baselineCalls, "head-move ran the baseline once; competing request ran none").toBe(
          1,
        );
        expect(h.events.indexOf("baseline")).toBeLessThan(h.events.indexOf("turn:before-release"));
        expect(h.events.indexOf("catchUp")).toBeGreaterThan(
          h.events.indexOf("turn:before-release"),
        );
        expect(h.events.indexOf("intake:taking a squeal run --all request")).toBeGreaterThan(
          h.events.indexOf("catchUp"),
        );
      },
    },
  ],
  "revision (code)": [
    {
      rule: "K4 fixed (011-460): dormant code edit calls wakeRemote once and runs baseline after turn",
      asker: "revision (code)",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
    },
    {
      rule: "K6: dormant deferred-by-policy stays dormant on code edit; facts match predicates",
      asker: "revision (code)",
      state: "dormant, deferred by policy",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
      check: (h) => {
        expect(h.wake.facts()).toEqual({ deferred: true, holdsTiers: true });
      },
    },
    {
      rule: "dormant-listed-unproven-code-edit-wakes",
      asker: "revision (code)",
      state: "dormant, listed",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
    },
    {
      rule: "revision-owes-keying-eager-wakes-later-after-turn",
      asker: "revision (code)",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: "owed work",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.workOwes = true;
      },
    },
    {
      rule: "revision-owes-keying-partial-deferred-opens-none-after-turn",
      asker: "revision (code)",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: "owed work",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
        h.workOwes = true;
      },
    },
    {
      rule: "revision-dormant-partial-deferred-code-edit-opens-all-after-turn",
      asker: "revision (code)",
      state: "dormant",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
      },
    },
  ],
  "revision (doc)": [
    {
      rule: "dormant-doc-edit-stays-dormant",
      asker: "revision (doc)",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
  ],
  "commit-ask": [
    {
      rule: "K2: commit-ask wakes owed runners after the turn via wakeLater",
      asker: "commit-ask",
      state: "deferred, runner stale",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "recheck",
      when: "after the turn",
      owed: [],
      answer: "at once",
    },
    {
      rule: "commit-ask-nothing-owed-does-not-wake",
      asker: "commit-ask",
      state: "deferred",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: [],
      answer: "at once",
    },
  ],
  started: [
    {
      rule: "started-launches-dormant-listing-when-nothing-owed-at-start",
      asker: "started",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: async (h) => {
        await h.wake.listingSettled();
        expect(h.listingCalls).toBe(1);
      },
    },
    {
      rule: "started-consumes-wake-asked-during-start",
      asker: "started",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: async (h) => {
        h.started = false;
        h.dirty = { paths: [SRC_CORE], added: [] };
        h.dormantListing = async () => {
          h.listingCalls += 1;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
        await h.lock.run(
          () => h.wake.inTurn({ kind: "start" }, { context: h.context, ledger: h.ledger }),
          "start with dirty path before context is set",
        );
        expect(h.remote.wakes, "wake deferred while context is still null").toBe(0);
        h.started = true;
        h.resetTraces();
      },
      check: async (h) => {
        await h.wake.listingSettled();
        expect(h.listingCalls, "listing skipped when start owed a wake").toBe(0);
      },
    },
    {
      rule: "started-consumes-wake-partial-deferred-opens-all-after-turn",
      asker: "started",
      state: "dormant",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: async (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
        h.started = false;
        h.dirty = { paths: [SRC_CORE], added: [] };
        await h.lock.run(
          () => h.wake.inTurn({ kind: "start" }, { context: h.context, ledger: h.ledger }),
          "start with dirty path under partial-deferred policy",
        );
        h.started = true;
        h.resetTraces();
      },
    },
  ],
  stop: [
    {
      rule: "K3: stop leaves dormant remote dormant",
      asker: "stop",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
    {
      rule: "stop-deferred-baseline-owed-opens-stop-runners",
      asker: "stop",
      state: "deferred, baseline owed",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
  ],
  "named-wait (resolved)": [
    {
      rule: "named-wait-resolved-deferred-work-owed-does-not-wake",
      asker: "named-wait (resolved)",
      state: "deferred, work owed",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["runner work"],
      answer: "at once",
    },
    {
      rule: "named-wait-relevant-path-wakes-dormant-and-runs-baseline",
      asker: "named-wait (resolved)",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
    {
      rule: "named-wait-resolved-deferred-runner-stale-opens-only-owing",
      asker: "named-wait (resolved)",
      state: "deferred, runner stale",
      opens: ["vitest"],
      remoteWakes: 0,
      catchUp: "recheck",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
  ],
  "named-wait (unresolved)": [
    {
      rule: "named-wait-unresolved-deferred-work-owed-wakes",
      asker: "named-wait (unresolved)",
      state: "deferred, work owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "owed work",
      when: "awaited",
      owed: [],
      answer: "taken after",
    },
  ],
  "named-wait (doc)": [
    {
      rule: "named-wait-doc-path-leaves-dormant-quiet",
      asker: "named-wait (doc)",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
  ],
  "named-wait (snapshot)": [
    {
      rule: "named-wait-snapshot-never-wakes-dormant",
      asker: "named-wait (snapshot)",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "this turn",
      owed: ["baseline"],
      answer: "at once",
    },
  ],
  "commit-wake": [
    {
      rule: "K9: commit-wake sets baselineOwed unlocked when listingFailed",
      asker: "commit-wake",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.ledger.listingFailed = true;
      },
    },
    {
      rule: "commit-wake-deferred-baseline-owed-opens-all",
      asker: "commit-wake",
      state: "deferred, baseline owed",
      opens: ["vitest", "nodeTest", "pytest"],
      remoteWakes: 0,
      catchUp: "baseline",
      when: "awaited",
      owed: [],
      answer: "at once",
    },
    {
      rule: "commit-wake-eager-no-debt-still-awaited",
      asker: "commit-wake",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "awaited",
      owed: [],
      answer: "at once",
    },
  ],
  "lease-bind": [
    {
      rule: "K5: lease-bind replays owed request with no key so still-unbound drops to background error",
      asker: "lease-bind",
      state: "lease wait",
      opens: [],
      remoteWakes: 2,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "taken after",
      setup: async (h) => {
        await expect(
          h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() })),
        ).rejects.toThrow(RemoteUnbound);
        h.resetTraces();
      },
      check: (h) => {
        expect(h.backgroundErrors).toHaveLength(1);
        expect(h.backgroundErrors[0]?.subject).toBe(
          "could not run a request that waited for a lease",
        );
        expect(String(h.backgroundErrors[0]?.error)).toContain(
          "nothing runs until a lease is claimed",
        );
      },
      after: async (h) => {
        // K5: because replay cleared the owed key, a later bind drops the request rather than replaying it.
        h.remote.bind();
        h.gate.remoteBound();
        await h.drainTracked();
        expect(
          h.intakeCalls.filter((c) => c.operation === "taking a squeal run --all request"),
        ).toHaveLength(0);
      },
    },
    {
      rule: "lease-bind-when-bound-runs-baseline-recovery-and-owed-request",
      asker: "lease-bind",
      state: "lease wait",
      opens: [],
      remoteWakes: 2,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "taken after",
      setup: async (h) => {
        await expect(
          h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() })),
        ).rejects.toThrow(RemoteUnbound);
        h.resetTraces();
        h.remote.bind();
      },
      check: (h) => {
        expect(h.intakeCalls.map((c) => c.operation)).toEqual([
          "taking a remote's recovery",
          "taking a squeal run --all request",
        ]);
      },
    },
    {
      rule: "lease-bind-partial-deferred-opens-all-and-tracks-wake",
      asker: "lease-bind",
      state: "lease wait",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "taken after",
      setup: (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
        h.remote.bind();
      },
      check: (h) => {
        expect(h.trackedStarts, "wake and lease requeue are both tracked").toBe(2);
      },
    },
    {
      rule: "lease-bind-nothing-owed-skips-wake",
      asker: "lease-bind",
      state: "eager",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: [],
      answer: "taken after",
      check: (h) => {
        expect(h.trackedStarts, "only lease requeue is tracked when nothing is owed").toBe(1);
      },
    },
  ],
  "listing-applied": [
    {
      rule: "listing-applied-under-lookup-only-keeps-remote-dormant",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.listingCalls).toBe(1);
        expect(h.pumpCalls).toBe(1);
      },
    },
    {
      rule: "listing-applied-with-held-failure-wakes-dormant",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: async (h) => {
        const key = await setupKeyedDormantListing(h);
        putStoredFailure(h, key);
      },
      check: (h) => {
        expect(h.listingCalls).toBe(1);
      },
    },
    {
      rule: "listing-applied-partial-deferred-held-failure-opens-all",
      asker: "listing-applied",
      state: "dormant",
      opens: ["pytest"],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: async (h) => {
        h.policy = PARTIAL_DEFERRED_POLICY;
        const key = await setupKeyedDormantListing(h);
        putStoredFailure(h, key);
      },
      check: (h) => {
        expect(h.listingCalls).toBe(1);
        expect(h.trackedStarts, "listing task and after-turn wake are both tracked").toBe(2);
      },
    },
    {
      rule: "listing-applied-with-miss-under-run-missing-wakes-dormant",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: async (h) => {
        h.policy = { ...h.policy, baseline: { onStart: "lookup-then-run-missing" } };
        await setupKeyedDormantListing(h);
      },
      check: (h) => {
        expect(h.listingCalls).toBe(1);
      },
    },
    {
      rule: "listing-dropped-when-scheduler-closed",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.closed = true;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls).toBe(0);
        expect(h.events).toContain("log:dormant listing dropped: the scheduler closed");
      },
    },
    {
      rule: "listing-dropped-when-install-awaited",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.awaitingInstall = true;
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls).toBe(0);
        expect(h.events).toContain("log:dormant listing dropped: an install is awaited");
      },
    },
    {
      rule: "listing-aborted-when-baseline-wakes-in-flight",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 1,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.wake.inTurn({ kind: "retry-taken" }, { context: h.context, ledger: h.ledger });
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls, "only wakeKeying pumped, not listing apply").toBe(1);
        expect(h.events).toContain("log:dormant listing ended: a wake or the close aborted it");
      },
    },
    {
      rule: "listing-dropped-when-remote-woke",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.remote.bind();
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls).toBe(0);
        expect(h.events).toContain("log:dormant listing dropped: the remote woke");
      },
    },
    {
      rule: "listing-dropped-when-revision-moved",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.ledger.revision = { ...h.ledger.revision, number: h.ledger.revision.number + 1 };
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls).toBe(0);
        expect(h.events).toContain("log:dormant listing dropped: the revision moved");
      },
    },
    {
      rule: "listing-dropped-when-install-happened",
      asker: "listing-applied",
      state: "dormant",
      opens: [],
      remoteWakes: 0,
      catchUp: null,
      when: "after the turn",
      owed: ["baseline"],
      answer: "at once",
      setup: (h) => {
        h.dormantListing = async () => {
          h.listingCalls += 1;
          h.installStamp = "stamp-2";
          return { testFiles: [TEST_A], environments: [], omitted: 0 };
        };
      },
      check: (h) => {
        expect(h.pumpCalls).toBe(0);
        expect(h.events).toContain("log:dormant listing dropped: an install happened");
      },
    },
  ],
};

const ROWS: readonly Row[] = Object.values(BY_ASKER).flat();

describe("runner wake table (row 011-459)", () => {
  it.each(ROWS)("$rule [$asker | $state]", async (row) => {
    const h = await createWakeHarness(row.state);
    if (row.setup !== undefined) await row.setup(h);
    const { when, answer } = await runAsker(h, row.asker);

    expect(h.heldRunners).toEqual(row.opens);
    expect(h.remote.wakes).toBe(row.remoteWakes);
    expect(summarizeCatchUp(h)).toBe(row.catchUp);
    expect(when).toBe(row.when);
    expect(answer).toBe(row.answer);
    if (row.check !== undefined) await row.check(h);

    const { owed, secondRequestSameTurn } = await observeOwed(h);
    expect(owed).toEqual(row.owed);
    if (row.catchUp === "baseline" && !row.owed.includes("baseline")) {
      expect(
        secondRequestSameTurn,
        "a second request after the baseline runs no second baseline and is taken in the same turn",
      ).toBe(true);
    }
    if (row.after !== undefined) await row.after(h);
  });

  it("does not compile a Request or NowRequest without runnerWake", () => {
    const base = fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() });
    const { runnerWake: _rw, ...withoutWake } = base;
    // @ts-expect-error: Request requires runnerWake
    const missingReq: Request<unknown> = withoutWake;

    const nowBase = observedRequest(() => {});
    const { runnerWake: _nw, ...withoutNowWake } = nowBase;
    // @ts-expect-error: NowRequest requires runnerWake
    const missingNow: NowRequest<boolean> = withoutNowWake;

    expect([missingReq, missingNow]).toHaveLength(2);
  });

  it("does not compile an AskerKind with no entry in RULES", () => {
    const exhaustive: Record<AskerKind, WakeRule> = RULES;
    const { stop: _stop, ...withoutStop } = RULES;
    // @ts-expect-error: every AskerKind requires an entry in RULES
    const missingEntry: Record<AskerKind, WakeRule> = withoutStop;
    // @ts-expect-error: a new asker kind with no entry in RULES does not compile
    const extraKind: Record<AskerKind | "unlisted-asker", WakeRule> = RULES;

    expect([exhaustive, missingEntry, extraKind]).toHaveLength(3);
  });

  it("K4 proof: a second gate.wakeRemote() while the first is in flight is a no-op", async () => {
    // 1. Real `remoteDormancy` from `src/core/runner-host/remote/dormant.ts`: synchronous idempotent wake.
    let wokeCalls = 0;
    const dormancy = remoteDormancy({
      lane: { provider: "ssh", start: "on-demand", runners: ["vitest", "node-test", "pytest"] },
      root: "/tmp/squeal-k4-proof",
      policy: () => DEFAULT_POLICY,
      woke: () => {
        wokeCalls += 1;
      },
    });
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote({ dormancy });
    const first = gate.wakeRemote();
    const second = gate.wakeRemote();
    await Promise.all([first, second]);
    expect(wokeCalls, "remoteDormancy fires woke once across back-to-back wakeRemote calls").toBe(
      1,
    );

    // 2. Async stack walk (as `pool-router.ts` `startWalk`): second call while in flight shares the walk.
    let walks = 0;
    let walking: Promise<void> | null = null;
    let finishWalk!: () => void;
    const stackGate = new RunnerGate(() => DEFAULT_POLICY);
    stackGate.attachRemote({
      dormancy: {
        dormant: () => walks === 0 || walking !== null,
        wake: () => {
          if (walking === null) {
            walks += 1;
            walking = new Promise<void>((resolve) => {
              finishWalk = () => {
                walking = null;
                resolve();
              };
            });
          }
          return walking;
        },
      },
    });
    const walkA = stackGate.wakeRemote();
    const walkB = stackGate.wakeRemote();
    expect(walks, "in-flight walk is not started twice").toBe(1);
    finishWalk();
    await Promise.all([walkA, walkB]);
    expect(walks).toBe(1);
  });

  it("K9 (011-460): close() clears owed lease-wait requests and unsubscribes", async () => {
    const h = await createWakeHarness("lease wait");
    await expect(
      h.wake.take(fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() })),
    ).rejects.toThrow(RemoteUnbound);
    h.resetTraces();
    h.wake.close();
    h.remote.bind();
    h.gate.remoteBound();
    await h.drainTracked();
    expect(h.intakeCalls).toHaveLength(0);
  });

  it("stop with no stop group opens nothing, also while a baseline is owed", async () => {
    // Stop's rule needs a non-empty runner list: an empty list would read as owing while a baseline is owed.
    const h = await createWakeHarness("deferred, baseline owed");
    h.policy = { ...h.policy, checks: h.policy.checks.filter((check) => check.at !== "stop") };
    h.resetTraces();
    expect(h.wake.ask({ kind: "stop" })).toBeNull();
    await h.drainTracked();
    expect(h.baselineCalls).toBe(0);
    expect(h.wake.facts().deferred).toBe(true);
  });

  it("S1 (011-460): RunnerWakeOpen.close() empties leaseOwed populated by a lease-wait refusal", async () => {
    const { open } = await createWakeOpen("lease wait");
    const req = fullSuiteRequest({}, { quiet: new BacklogQuiet(), warmUp: new WarmUp() });
    await expect(
      open.afterWake(
        { runners: ALL_RUNNERS, route: "awaited", readsHead: false, rule: RULES.request },
        req as Request<unknown, unknown>,
        async () => undefined,
        "run-all",
      ),
    ).rejects.toThrow(RemoteUnbound);
    expect(open.leaseOwed.size, "lease-wait refusal recorded owed request").toBe(1);
    expect(open.leaseOwed.has("run-all")).toBe(true);
    open.close();
    expect(open.leaseOwed.size, "RunnerWakeOpen.close() empties leaseOwed").toBe(0);
  });
});
