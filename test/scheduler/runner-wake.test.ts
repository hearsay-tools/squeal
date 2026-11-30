import { describe, expect, it } from "vitest";
import { askRetry } from "../../src/core/retry/records.js";
import { fullSuiteRequest } from "../../src/core/scheduler/checkpoint-requests.js";
import { importRequest, observedRequest } from "../../src/core/scheduler/imports-waiting.js";
import { narrowRequest } from "../../src/core/scheduler/narrow-run.js";
import { outageRecoveryRequest } from "../../src/core/scheduler/outage-recovery.js";
import { BacklogQuiet } from "../../src/core/scheduler/quiet.js";
import { RemoteUnbound } from "../../src/core/scheduler/remote-unbound.js";
import {
  focusRequest,
  groupRequest,
  promoteRequest,
} from "../../src/core/scheduler/request-intake-requests.js";
import type { NowRequest, Request } from "../../src/core/scheduler/request-intake-types.js";
import { retryRequest } from "../../src/core/scheduler/retries.js";
import type { GatedRunner } from "../../src/core/scheduler/runner-gate.js";
import { WarmUp } from "../../src/core/scheduler/warm-up.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { FileChange } from "../../src/core/types/revision.js";
import {
  createWakeHarness,
  DOC_README,
  SRC_CORE,
  TEST_A,
  TEST_B,
  type WakeHarness,
  type WakeState,
} from "./runner-wake-fixture.js";

/*
 * Row 011-459: runner-wake table test (`research/runner-wake.md`, "Tests").
 * Pins today's behaviour for every asker and state that differ, keeping and
 * naming the ten disagreements K1 to K10. A `Record<AskerName, ...>` makes a
 * new asker fail typecheck without rows.
 */

type AskerName =
  | "run --all"
  | "run <group>"
  | "run <group> (lint)"
  | "run <group> <path>"
  | "retry"
  | "import-retry"
  | "promote"
  | "promote (no file)"
  | "focus"
  | "import"
  | "refreshObserved"
  | "requeueUnknown"
  | "start"
  | "retry-taken"
  | "head-move"
  | "revision (code)"
  | "revision (doc)"
  | "commit-ask"
  | "started"
  | "stop"
  | "named-wait (resolved)"
  | "named-wait (unresolved)"
  | "named-wait (snapshot)"
  | "commit-wake"
  | "lease-bind"
  | "listing-applied";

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
  /** Optional extra assertion (e.g. K1 pump count, K5 background error, K7 replay count). */
  readonly check?: (h: WakeHarness) => Promise<void> | void;
}

const CODE_CHANGE: FileChange = { path: SRC_CORE, oldHash: "a", newHash: "b" };
const DOC_CHANGE: FileChange = { path: DOC_README, oldHash: "a", newHash: "b" };
const UNRESOLVED_PATH = "src/brand-new.ts" as RelativePath;
const FAKE_KEY = "a".repeat(64) as CheckKey;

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
      return h.wake.take(retryRequest());
    case "import-retry":
      return h.wake.take(retryRequest({ importRetries: true }));
    case "promote":
      return h.wake.take(promoteRequest([TEST_A], 10_000));
    case "promote (no file)":
      return h.wake.take(promoteRequest([], 10_000));
    case "focus":
      return h.wake.take(focusRequest([TEST_A], ["runs"], 10_000));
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
  return runNonRequestAsker(h, asker);
}

const NON_REQUEST_HANDLERS: Readonly<
  Record<string, (h: WakeHarness) => Promise<{ when: WhenKind; answer: AnswerKind }>>
> = {
  start: async (h) => {
    await h.wake.inTurn({ kind: "start" }, { context: h.context, ledger: h.ledger });
    await h.drainTracked();
    return { when: h.baselineCalls > 0 ? "awaited" : "this turn", answer: "at once" };
  },
  "retry-taken": async (h) => {
    await h.wake.inTurn({ kind: "retry-taken" }, { context: h.context, ledger: h.ledger });
    await h.drainTracked();
    return { when: h.remote.wakes > 0 ? "after the turn" : "this turn", answer: "at once" };
  },
  "head-move": async (h) => {
    await h.wake.inTurn({ kind: "head-move" }, { context: h.context, ledger: h.ledger });
    return { when: h.baselineCalls > 0 ? "awaited" : "this turn", answer: "at once" };
  },
  "revision (code)": async (h) => {
    await h.wake.inTurn(
      { kind: "revision", changes: [CODE_CHANGE] },
      { context: h.context, ledger: h.ledger },
    );
    await h.drainTracked();
    return {
      when: h.remote.wakes > 0 || h.baselineCalls > 0 ? "after the turn" : "this turn",
      answer: "at once",
    };
  },
  "revision (doc)": async (h) => {
    await h.wake.inTurn(
      { kind: "revision", changes: [DOC_CHANGE] },
      { context: h.context, ledger: h.ledger },
    );
    await h.drainTracked();
    return { when: "this turn", answer: "at once" };
  },
  "commit-ask": async (h) => {
    await h.wake.inTurn(
      { kind: "commit-ask", group: "commit-tests" },
      { context: h.context, ledger: h.ledger },
    );
    await h.drainTracked();
    return {
      when: h.heldRunners.length > 0 || h.baselineCalls > 0 ? "after the turn" : "this turn",
      answer: "at once",
    };
  },
  started: async (h) => {
    h.wake.ask({ kind: "started" });
    await h.drainTracked();
    return {
      when: h.remote.wakes > 0 || h.listingCalls > 0 ? "after the turn" : "this turn",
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
  "named-wait (snapshot)": (h) => runNamedWait(h, [SRC_CORE], "snapshot"),
  "commit-wake": async (h) => {
    const opening = h.wake.ask({ kind: "commit-wake" });
    if (opening === null) return { when: "this turn", answer: "at once" };
    await opening;
    return { when: "awaited", answer: "at once" };
  },
  "lease-bind": async (h) => {
    h.gate.remoteBound();
    await h.drainTracked();
    return {
      when: "after the turn",
      answer: h.intakeCalls.length > 0 ? "taken after" : "at once",
    };
  },
  "listing-applied": async (h) => {
    h.wake.ask({ kind: "started" });
    await h.wake.listingSettled();
    await h.drainTracked();
    return { when: "after the turn", answer: "at once" };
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
  asker: AskerName,
): Promise<{ when: WhenKind; answer: AnswerKind }> {
  const handler = NON_REQUEST_HANDLERS[asker];
  if (handler === undefined) throw new Error(`unhandled asker: ${asker}`);
  return handler(h);
}

function summarizeCatchUp(h: WakeHarness): CatchUpKind {
  if (h.baselineCalls > 0) return "baseline";
  if (h.queueWakeCalls > 0) return "recheck";
  if (h.catchUpCalls > 0) return "owed work";
  return null;
}

function summarizeOwed(h: WakeHarness, hadBaselineOwed: boolean): string[] {
  const owed: string[] = [];
  const stillBaselineOwed = h.wake.facts().holdsTiers || (hadBaselineOwed && h.baselineCalls === 0);
  if (stillBaselineOwed) owed.push("baseline");
  if (h.workOwes) owed.push("runner work");
  return owed;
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
      check: async (h) => {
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
      rule: "K9: closed passes to intake without opening; close keeps owed requests",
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
      check: async (h) => {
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
      check: async (h) => {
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
  ],
  "retry-taken": [
    {
      rule: "retry-taken-wakes-dormant-remote",
      asker: "retry-taken",
      state: "dormant",
      opens: [],
      remoteWakes: 2,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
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
  ],
  "revision (code)": [
    {
      rule: "K4: dormant code edit calls wakeRemote twice and runs baseline after turn",
      asker: "revision (code)",
      state: "dormant",
      opens: [],
      remoteWakes: 2,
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
      remoteWakes: 2,
      catchUp: "baseline",
      when: "after the turn",
      owed: [],
      answer: "at once",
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
  ],
};

const ROWS: readonly Row[] = Object.values(BY_ASKER).flat();

describe("runner wake table (row 011-459)", () => {
  it.each(ROWS)("$rule [$asker | $state]", async (row) => {
    const h = await createWakeHarness(row.state);
    const hadBaselineOwed = h.wake.facts().holdsTiers || row.state === "deferred, baseline owed";
    if (row.setup !== undefined) await row.setup(h);
    const { when, answer } = await runAsker(h, row.asker);

    expect(h.heldRunners).toEqual(row.opens);
    expect(h.remote.wakes).toBe(row.remoteWakes);
    expect(summarizeCatchUp(h)).toBe(row.catchUp);
    expect(when).toBe(row.when);
    expect(summarizeOwed(h, hadBaselineOwed)).toEqual(row.owed);
    expect(answer).toBe(row.answer);
    if (row.check !== undefined) await row.check(h);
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
});
