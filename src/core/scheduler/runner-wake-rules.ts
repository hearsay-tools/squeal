import type { CheckRunner } from "../types/check-groups.js";
import type { RelativePath } from "../types/common.js";
import type { SyncRead } from "../types/daemon.js";
import type { Policy } from "../types/policy.js";
import type { FileChange } from "../types/revision.js";
import type { SchedulerContext } from "./context.js";
import {
  commitRunners,
  fileRunners,
  groupRunners,
  keyingDeferred,
  stopRunners,
} from "./deferred-keying.js";
import type { Ledger } from "./ledger.js";
import { RemoteUnbound } from "./remote-unbound.js";
import type { Opens } from "./request-intake-types.js";
import { ALL_RUNNERS, type RunnerGate } from "./runner-gate.js";
import type { Asker, TurnAsker } from "./runner-wake.js";
import { anyTestRelevant, storedEnvironmentFiles, type WakeHintSources } from "./wake-hint.js";

/*
 * Row 011-460 (`research/runner-wake.md`, decisions 3 and 5): every asker's
 * wake rule lives in one value, `RULES satisfies Record<AskerKind, WakeRule>`.
 * Each entry owns its ordered wake cases (`when`, `opens`, `route`, `readsHead`),
 * its named rule effects, and each preserved K-table flag (K2, K3, K5, K7, K8,
 * K9's unlocked write, K10). `decideWake` is the one pure decision function.
 */

/** Every asker kind the runner wake decides for. */
export type AskerKind =
  | "request"
  | TurnAsker["kind"]
  | Asker["kind"]
  | "lease-bind"
  | "listing-applied";

/** Closed union of wake conditions evaluated lazily against `WakeFacts`. */
export type WakeCondition =
  | "always"
  | "request-needs-wake"
  | "owes-runners"
  | "started-nonempty-owes"
  | "baseline-owed-nonempty"
  | "keying-owed-not-deferred"
  | "dormant-not-deferred"
  | "dormant-owed-at-start"
  | "dormant-relevant-change"
  | "named-wait-resolves";

/** Closed union of runner sets an asker case opens. */
export type WakeOpens = "all" | "declared" | "group" | "stop" | "commit" | "named-wait" | "none";

/** Closed union of routes by which the carrier runs a decided wake. */
export type WakeRoute = "awaited" | "in-turn" | "after-turn";

/** When this asker aborts an in-flight dormant listing: on any wake, or even when no case holds. */
export type ListingAbort = "on-wake" | "always";

/** One ordered decision case on an asker's rule. First matching case wins. */
export interface WakeCase {
  readonly when: WakeCondition;
  readonly opens: WakeOpens;
  readonly route: WakeRoute;
  /** Whether the carrier reads HEAD first and skips the wake when HEAD matches the ledger. */
  readonly readsHead?: boolean;
}

/** One asker's wake rule: its ordered cases, named effects, and preserved K-table flags. */
export interface WakeRule {
  /** Ordered wake cases; first whose `when` holds is the decision, none means no wake. */
  readonly cases: readonly WakeCase[];
  /** K3 (proposed 011-462): whether this asker may wake a dormant remote (`false` on `stop`). */
  readonly wakesDormant: boolean;
  /** Dormant-only background wakes skip when the policy defers keying (D14.4, D14.5). */
  readonly skipWhenKeyingDeferred: boolean;
  /** D28.3: `"always"` aborts an in-flight dormant listing even when no case holds. */
  readonly abortsListing: ListingAbort;
  /** D14.3: a wake decided before the scheduler sets its context is remembered for `started`. */
  readonly rememberBeforeStart: boolean;
  /** D14.3: consumes the wake remembered before the start (`started`). */
  readonly consumesWakeAtStart: boolean;
  /**
   * K2 (proposed 011-463): HEAD move runs only the owed baseline inline inside `#pass`,
   * skipping recheck (`queueWake`), `pump()`, and `afterTier`.
   */
  readonly k2SkipRecheckAndWait: boolean;
  /**
   * K5 (proposed 011-464): replay owed lease-wait requests with `ALL_RUNNERS` and no owed key,
   * so a still-unbound stack drops them to a background error instead of re-owing.
   */
  readonly k5ReplayAllWithoutKey: boolean;
  /**
   * K7 (proposed 011-465): keep a narrow run's path list in its lease-wait owed key
   * (`group <group> <paths>`).
   */
  readonly k7KeepNarrowPathsInOwedKey: boolean;
  /**
   * K8 (proposed 011-466): a request naming no runner (e.g. a lint group) still runs an owed baseline.
   */
  readonly k8EmptyRunnersWakeBaseline: boolean;
  /**
   * K9 (first half): write `baselineOwed = true` outside the lock when `ledger.listingFailed` is set.
   */
  readonly k9UnlockedBaselineWriteOnListingFailed: boolean;
  /**
   * K10 (proposed 011-467): `inTurn(start)` never launches the dormant listing itself;
   * only `ask(started)` does, so install-end never launches it.
   */
  readonly k10SkipDormantListing: boolean;
  /** Whether this asker launches the dormant listing after the start turn (`started`). */
  readonly launchesListing: boolean;
  /** D21.3: whether this asker queues files that waited for a lease (`lease-bind`). */
  readonly requeuesLeaseWaited: boolean;
  /** D21.4: whether this asker replays requests owed during a lease wait (`lease-bind`). */
  readonly replaysLeaseOwed: boolean;
  /** Background error subject for wakes tracked after the turn. */
  readonly backgroundErrorSubject?: string;
}

const DEFAULT_RULE: Omit<WakeRule, "cases"> = {
  wakesDormant: true,
  skipWhenKeyingDeferred: false,
  abortsListing: "on-wake",
  rememberBeforeStart: false,
  consumesWakeAtStart: false,
  k2SkipRecheckAndWait: false,
  k5ReplayAllWithoutKey: false,
  k7KeepNarrowPathsInOwedKey: false,
  k8EmptyRunnersWakeBaseline: false,
  k9UnlockedBaselineWriteOnListingFailed: false,
  k10SkipDormantListing: false,
  launchesListing: false,
  requeuesLeaseWaited: false,
  replaysLeaseOwed: false,
};

const OPEN_ERROR_SUBJECT = "could not open the runner for a request";

/**
 * The one table of per-asker wake rules. Adding an `Asker` or `TurnAsker`
 * kind without an entry here fails typecheck.
 */
export const RULES = {
  request: {
    ...DEFAULT_RULE,
    cases: [{ when: "request-needs-wake", opens: "declared", route: "awaited" }],
    k7KeepNarrowPathsInOwedKey: true, // K7 (proposed 011-465)
    k8EmptyRunnersWakeBaseline: true, // K8 (proposed 011-466)
  },
  start: {
    ...DEFAULT_RULE,
    cases: [{ when: "dormant-owed-at-start", opens: "all", route: "after-turn" }],
    skipWhenKeyingDeferred: true,
    rememberBeforeStart: true,
    k10SkipDormantListing: true, // K10 (proposed 011-467)
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "retry-taken": {
    ...DEFAULT_RULE,
    cases: [{ when: "dormant-not-deferred", opens: "all", route: "after-turn" }],
    skipWhenKeyingDeferred: true,
    abortsListing: "always",
    rememberBeforeStart: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "head-move": {
    ...DEFAULT_RULE,
    cases: [{ when: "baseline-owed-nonempty", opens: "commit", route: "in-turn", readsHead: true }],
    k2SkipRecheckAndWait: true, // K2 (proposed 011-463)
  },
  revision: {
    ...DEFAULT_RULE,
    cases: [
      { when: "keying-owed-not-deferred", opens: "none", route: "after-turn" },
      { when: "dormant-relevant-change", opens: "all", route: "after-turn" },
    ],
    skipWhenKeyingDeferred: true,
    rememberBeforeStart: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "commit-ask": {
    ...DEFAULT_RULE,
    cases: [{ when: "owes-runners", opens: "group", route: "after-turn" }],
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  started: {
    ...DEFAULT_RULE,
    cases: [{ when: "dormant-owed-at-start", opens: "all", route: "after-turn" }],
    skipWhenKeyingDeferred: true,
    abortsListing: "always",
    rememberBeforeStart: true,
    consumesWakeAtStart: true,
    launchesListing: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  stop: {
    ...DEFAULT_RULE,
    cases: [{ when: "started-nonempty-owes", opens: "stop", route: "awaited" }],
    wakesDormant: false, // K3 (proposed 011-462)
  },
  "named-wait": {
    ...DEFAULT_RULE,
    cases: [{ when: "named-wait-resolves", opens: "named-wait", route: "awaited" }],
  },
  "commit-wake": {
    ...DEFAULT_RULE,
    cases: [{ when: "always", opens: "all", route: "awaited" }],
    k9UnlockedBaselineWriteOnListingFailed: true, // K9 (first half)
  },
  "lease-bind": {
    ...DEFAULT_RULE,
    cases: [{ when: "owes-runners", opens: "all", route: "after-turn" }],
    k5ReplayAllWithoutKey: true, // K5 (proposed 011-464)
    requeuesLeaseWaited: true,
    replaysLeaseOwed: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "listing-applied": {
    ...DEFAULT_RULE,
    cases: [{ when: "dormant-not-deferred", opens: "all", route: "after-turn" }],
    skipWhenKeyingDeferred: true,
    abortsListing: "always",
    rememberBeforeStart: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
} as const satisfies Record<AskerKind, WakeRule>;

/** Unpacked asker payload passed to `decideWake`. */
export interface WakePayload {
  readonly open?: Opens;
  readonly group?: string;
}

/** Lazy read functions the carrier supplies to `decideWake`. */
export interface WakeFacts {
  readonly policy: () => Policy;
  readonly started: () => boolean;
  readonly baselineOwed: () => boolean;
  readonly workOwes: () => boolean;
  readonly remoteDormant: () => boolean;
  readonly keyingDeferred: () => boolean;
  readonly gateOwing: (runners: readonly CheckRunner[]) => boolean;
  readonly owedAtStart?: () => boolean;
  readonly hasTestRelevantChange?: () => boolean;
  readonly namedWait?: (wakesDormant: boolean) => readonly CheckRunner[] | null;
}

/** Pure wake decision returned by `decideWake`. */
export interface WakeDecision {
  readonly runners: readonly CheckRunner[];
  readonly route: WakeRoute;
  readonly readsHead: boolean;
  readonly rule: WakeRule;
}

interface ConditionContext {
  readonly rule: WakeRule;
  readonly facts: WakeFacts;
  readonly runners: () => readonly CheckRunner[];
  readonly resolveNamedWait: () => readonly CheckRunner[] | null;
}

function owesKeying(facts: WakeFacts): boolean {
  return facts.baselineOwed() || facts.workOwes();
}

function owesFor(facts: WakeFacts, runners: readonly CheckRunner[]): boolean {
  return owesKeying(facts) || facts.gateOwing(runners);
}

function runnerDeferred(facts: WakeFacts): boolean {
  return facts.keyingDeferred() || facts.remoteDormant();
}

function dormantAllows(rule: WakeRule, facts: WakeFacts): boolean {
  if (!rule.wakesDormant || !facts.remoteDormant()) return false;
  return !(rule.skipWhenKeyingDeferred && facts.keyingDeferred());
}

/** Each closed `WakeCondition` name is implemented once here. */
const CONDITIONS: Readonly<Record<WakeCondition, (ctx: ConditionContext) => boolean>> = {
  always: () => true,
  "request-needs-wake": ({ rule, facts, runners }) => {
    const chosen = runners();
    if (chosen.length === 0 && !rule.k8EmptyRunnersWakeBaseline) return false;
    if (!rule.wakesDormant) return !facts.remoteDormant() && owesFor(facts, chosen);
    return owesFor(facts, chosen) || facts.remoteDormant();
  },
  "owes-runners": ({ rule, facts, runners }) => {
    const chosen = runners();
    if (!rule.wakesDormant && facts.remoteDormant()) return false;
    return owesFor(facts, chosen);
  },
  "started-nonempty-owes": ({ rule, facts, runners }) => {
    if (!facts.started()) return false;
    const chosen = runners();
    if (chosen.length === 0) return false;
    if (!rule.wakesDormant && facts.remoteDormant()) return false;
    return owesFor(facts, chosen);
  },
  "baseline-owed-nonempty": ({ facts, runners }) => facts.baselineOwed() && runners().length > 0,
  "keying-owed-not-deferred": ({ facts }) => owesKeying(facts) && !runnerDeferred(facts),
  "dormant-not-deferred": ({ rule, facts }) => dormantAllows(rule, facts),
  "dormant-owed-at-start": ({ rule, facts }) =>
    (facts.owedAtStart?.() ?? false) && dormantAllows(rule, facts),
  "dormant-relevant-change": ({ rule, facts }) =>
    dormantAllows(rule, facts) && (facts.hasTestRelevantChange?.() ?? false),
  "named-wait-resolves": ({ resolveNamedWait }) => {
    const resolved = resolveNamedWait();
    return resolved !== null && resolved.length > 0;
  },
};

function resolveCaseRunners(
  opens: WakeOpens,
  payload: WakePayload,
  facts: WakeFacts,
  resolveNamedWait: () => readonly CheckRunner[] | null,
): readonly CheckRunner[] {
  switch (opens) {
    case "all":
      return ALL_RUNNERS;
    case "declared":
      return payload.open === undefined ? [] : resolveOpens(facts.policy(), payload.open);
    case "group":
      return payload.group === undefined ? [] : groupRunners(facts.policy(), payload.group);
    case "stop":
      return stopRunners(facts.policy());
    case "commit":
      return commitRunners(facts.policy());
    case "named-wait":
      return resolveNamedWait() ?? [];
    case "none":
      return [];
  }
}

/**
 * Pure entry decision: reads `RULES[kind].cases` in order, evaluates each
 * condition lazily against `facts`, and returns the first matching decision
 * or `null` when no case holds.
 */
export function decideWake(
  kind: AskerKind,
  payload: WakePayload,
  facts: WakeFacts,
): WakeDecision | null {
  const rule: WakeRule = RULES[kind];
  let namedWaitResult: readonly CheckRunner[] | null | undefined;
  const resolveNamedWait = (): readonly CheckRunner[] | null => {
    if (namedWaitResult === undefined) {
      namedWaitResult = facts.namedWait?.(rule.wakesDormant) ?? null;
    }
    return namedWaitResult;
  };
  for (const wakeCase of rule.cases) {
    let resolved: readonly CheckRunner[] | undefined;
    const runners = (): readonly CheckRunner[] => {
      if (resolved === undefined) {
        resolved = resolveCaseRunners(wakeCase.opens, payload, facts, resolveNamedWait);
      }
      return resolved;
    };
    if (CONDITIONS[wakeCase.when]({ rule, facts, runners, resolveNamedWait })) {
      return {
        runners: runners(),
        route: wakeCase.route,
        readsHead: wakeCase.readsHead ?? false,
        rule,
      };
    }
  }
  return null;
}

/**
 * K7 (proposed 011-465): resolves a request's lease-wait owed key under `rule`.
 * With `k7KeepNarrowPathsInOwedKey`, a narrow run's path list stays in the key
 * (`group <group> <paths>`); otherwise it collapses to `group <group>`.
 */
export function resolveOwedKey(owed: string, rule: WakeRule): string {
  if (rule.k7KeepNarrowPathsInOwedKey) return owed;
  return owed.replace(/^(group \S+) .+$/, "$1");
}

/** Resolves a request's declared `Opens` against `policy`. */
export function resolveOpens(policy: Policy, opens: Opens): readonly CheckRunner[] {
  if (opens === "all") return ALL_RUNNERS;
  if ("group" in opens) return groupRunners(policy, opens.group);
  return fileRunners(policy, opens.files);
}

/** Spec 026 D1 (K6 predicate 1): whether runner keying waits for a request under `policy`. */
export function isKeyingDeferred(policy: Policy): boolean {
  return keyingDeferred(policy);
}

/** Spec 026 D14.2 (K6 predicate 2): the remote lane is dormant (`RunnerGate.remoteDormant`). */
export function isRemoteDormant(gate: RunnerGate | undefined): boolean {
  return gate?.remoteDormant() ?? false;
}

/**
 * Spec 026 D14.2 (K6 predicate 3): runner work waits for a request or a wake:
 * the policy defers the keying (D1), or the remote is dormant. The D2 exit
 * and the listing wait read `isKeyingDeferred` alone.
 */
export function isRunnerDeferred(policy: Policy, gate: RunnerGate | undefined): boolean {
  return isKeyingDeferred(policy) || isRemoteDormant(gate);
}

/**
 * D14.4 as the repair of row 026-67 reads it (D28.5): the worktree has a
 * closure index when every listed file has a closure in the key index and
 * no dormant listing was applied since the last baseline. After one, until
 * a woken baseline ran, any code or include-glob path wakes: the closures
 * came from the store unproven, and an unknown file's text promises that a
 * code edit starts the remote.
 */
export function hasClosureIndex(
  context: SchedulerContext,
  ledger: Ledger,
  listedUnproven: boolean,
): boolean {
  if (ledger.files.size === 0 || listedUnproven) return false;
  const { index } = context.keys;
  for (const file of ledger.files.values()) {
    if (index.closure(file.ref) === undefined) return false;
  }
  return true;
}

/** D14.4: what the wake hint reads, from this worktree's ledger and key index and the store. */
export function buildWakeHint(
  context: SchedulerContext,
  ledger: Ledger,
  listedUnproven: boolean,
): WakeHintSources {
  const { reverse } = context.keys.index;
  let stored: ReadonlySet<RelativePath> | undefined;
  return {
    policy: context.policy,
    listed: new Set([...ledger.files.values()].map((file) => file.ref.path)),
    inClosureIndex: (path) => reverse.referencing([path]).length > 0,
    hasClosureIndex: hasClosureIndex(context, ledger, listedUnproven),
    storedClosurePaths: () =>
      new Set(context.store.testFiles.list().flatMap((record) => record.closure.paths)),
    isEnvironmentInput: (path) => {
      if (context.keys.isEnvironmentInput(path)) return true;
      stored ??= storedEnvironmentFiles(context.store, context.worktreeId);
      return stored.has(path);
    },
  };
}

/**
 * Spec 026 D14.4 (row 026-62): whether any change in `changes` is
 * test-relevant under the wake hint, counting changes with no earlier content
 * as added.
 */
export function changesTestRelevant(
  changes: readonly FileChange[],
  context: SchedulerContext,
  ledger: Ledger,
  listedUnproven: boolean,
): boolean {
  const paths = changes.map((change) => change.path);
  const added = changes.filter((change) => change.oldHash === null).map((c) => c.path);
  return anyTestRelevant(paths, buildWakeHint(context, ledger, listedUnproven), added);
}

/** Inputs to `decideNamedWake`. */
export interface NamedWakeInput {
  readonly context: SchedulerContext | null;
  readonly ledger: Ledger | null;
  readonly gate: RunnerGate | undefined;
  readonly baselineOwed: boolean;
  readonly workOwes: boolean;
  readonly listedUnproven: boolean;
}

/**
 * Review 0.1.616 B2 (D1.4): the runners a named wait's `paths` open
 * before their readers are read; `null`: none. A deferred runner never
 * listed here may read any path; one that only owes work, or a start
 * that keyed nothing, opens when a path is neither a listed test file
 * nor read by one, such as a test file added since.
 */
export function decideNamedWake(
  paths: readonly RelativePath[],
  read: SyncRead,
  input: NamedWakeInput,
  wakesDormant: boolean,
): readonly CheckRunner[] | null {
  const { context, ledger, gate, baselineOwed, workOwes, listedUnproven } = input;
  if (context === null || ledger === null || paths.length === 0) return null;
  // Spec 026 D14.5: a snapshot read never wakes; a wait wakes a dormant remote on a test-relevant path.
  if (read === "snapshot") return null;
  if (isRemoteDormant(gate)) {
    if (!wakesDormant) return null;
    return anyTestRelevant(paths, buildWakeHint(context, ledger, listedUnproven))
      ? ALL_RUNNERS
      : null;
  }
  const { reverse } = context.keys.index;
  const listed = new Set([...ledger.files.values()].map((file) => file.ref.path));
  const unresolved = paths.some(
    (path) => !listed.has(path) && reverse.referencing([path]).length === 0,
  );
  if (baselineOwed || (unresolved && workOwes)) return ALL_RUNNERS;
  const runners = gate?.owing(ALL_RUNNERS, !unresolved) ?? [];
  return runners.length === 0 ? null : runners;
}

/**
 * Review 0.1.673 B1 (spec 026 D21.2, D21.4): refusal error when a stack
 * bound to no pool cannot take a request.
 */
export function remoteUnboundError(
  why: string,
  waits: boolean,
  owe: string | undefined,
): RemoteUnbound {
  const after = !waits
    ? ""
    : owe === undefined
      ? "; nothing runs until a lease is claimed"
      : "; the request runs once a lease is claimed";
  return new RemoteUnbound(`remote ${why}${after}`);
}
