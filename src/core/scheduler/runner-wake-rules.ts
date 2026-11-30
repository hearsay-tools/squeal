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
 * wake rule lives in one value, `RULES satisfies Record<AskerKind, WakeRule>`,
 * and each kept K rule (K2, K3, K5, K7, K8, K9's unlocked write, K10) is a
 * named flag on it.
 */

/** Every asker kind the runner wake decides for. */
export type AskerKind =
  | "request"
  | TurnAsker["kind"]
  | Asker["kind"]
  | "lease-bind"
  | "listing-applied";

/** Where a wake runs relative to a lock turn. */
export type WakeTiming = "awaited" | "inline" | "after-turn" | "start";

/** One asker's wake rule, with preserved K-table flags named explicitly. */
export interface WakeRule {
  /** Where the wake runs relative to a lock turn: awaited outside, inline inside, tracked after, or start. */
  readonly timing: WakeTiming;
  /** K3 (proposed 011-462): whether this asker may wake a dormant remote (`false` on `stop`). */
  readonly wakesDormant: boolean;
  /** Dormant-only background wakes skip when the policy defers keying (D14.4, D14.5). */
  readonly skipWhenKeyingDeferred: boolean;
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
  /** Background error subject for wakes tracked after the turn. */
  readonly backgroundErrorSubject?: string;
}

const DEFAULT_RULE: WakeRule = {
  timing: "awaited",
  wakesDormant: true,
  skipWhenKeyingDeferred: false,
  k2SkipRecheckAndWait: false,
  k5ReplayAllWithoutKey: false,
  k7KeepNarrowPathsInOwedKey: false,
  k8EmptyRunnersWakeBaseline: false,
  k9UnlockedBaselineWriteOnListingFailed: false,
  k10SkipDormantListing: false,
  launchesListing: false,
};

const OPEN_ERROR_SUBJECT = "could not open the runner for a request";

/**
 * The one table of per-asker wake rules. Adding an `Asker` or `TurnAsker`
 * kind without an entry here fails typecheck.
 */
export const RULES = {
  request: {
    ...DEFAULT_RULE,
    timing: "awaited",
    k7KeepNarrowPathsInOwedKey: true, // K7 (proposed 011-465)
    k8EmptyRunnersWakeBaseline: true, // K8 (proposed 011-466)
  },
  start: {
    ...DEFAULT_RULE,
    timing: "start",
    skipWhenKeyingDeferred: true,
    k10SkipDormantListing: true, // K10 (proposed 011-467)
  },
  "retry-taken": {
    ...DEFAULT_RULE,
    timing: "after-turn",
    skipWhenKeyingDeferred: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "head-move": {
    ...DEFAULT_RULE,
    timing: "inline",
    k2SkipRecheckAndWait: true, // K2 (proposed 011-463)
  },
  revision: {
    ...DEFAULT_RULE,
    timing: "after-turn",
    skipWhenKeyingDeferred: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "commit-ask": {
    ...DEFAULT_RULE,
    timing: "after-turn", // K2: commit ask wakes owed runners after the turn via wakeLater
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  started: {
    ...DEFAULT_RULE,
    timing: "after-turn",
    skipWhenKeyingDeferred: true,
    launchesListing: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  stop: {
    ...DEFAULT_RULE,
    timing: "awaited",
    wakesDormant: false, // K3 (proposed 011-462)
  },
  "named-wait": {
    ...DEFAULT_RULE,
    timing: "awaited",
  },
  "commit-wake": {
    ...DEFAULT_RULE,
    timing: "awaited",
    k9UnlockedBaselineWriteOnListingFailed: true, // K9 (first half)
  },
  "lease-bind": {
    ...DEFAULT_RULE,
    timing: "after-turn",
    k5ReplayAllWithoutKey: true, // K5 (proposed 011-464)
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
  "listing-applied": {
    ...DEFAULT_RULE,
    timing: "after-turn",
    skipWhenKeyingDeferred: true,
    backgroundErrorSubject: OPEN_ERROR_SUBJECT,
  },
} as const satisfies Record<AskerKind, WakeRule>;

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

/** D1.4: the runners Stop opens under `policy`. */
export function stopWakeRunners(policy: Policy): readonly CheckRunner[] {
  return stopRunners(policy);
}

/** D1.4: the runners a commit opens under `policy`. */
export function commitWakeRunners(policy: Policy): readonly CheckRunner[] {
  return commitRunners(policy);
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
 * Spec 026 D14.4, D14.5: whether a revision's `changes` wake a dormant
 * remote: one is test-relevant, a change with no earlier content counted
 * as added (row 026-62), and the policy keys without a request. Under a
 * policy that defers the keying, D1's explicit requests wake it.
 */
export function doesDormantWake(
  changes: readonly FileChange[],
  context: SchedulerContext,
  ledger: Ledger,
  policy: Policy,
  gate: RunnerGate | undefined,
  listedUnproven: boolean,
): boolean {
  const rule = RULES.revision;
  if (!rule.wakesDormant || !isRemoteDormant(gate)) return false;
  if (rule.skipWhenKeyingDeferred && isKeyingDeferred(policy)) return false;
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
): readonly CheckRunner[] | null {
  const { context, ledger, gate, baselineOwed, workOwes, listedUnproven } = input;
  if (context === null || ledger === null || paths.length === 0) return null;
  // Spec 026 D14.5: a snapshot read never wakes; a wait wakes a dormant remote on a test-relevant path.
  if (read === "snapshot") return null;
  if (isRemoteDormant(gate)) {
    if (!RULES["named-wait"].wakesDormant) return null;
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
