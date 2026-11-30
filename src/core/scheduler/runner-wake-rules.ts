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
import { anyTestRelevant, storedEnvironmentFiles, type WakeHintSources } from "./wake-hint.js";

/*
 * Row 011-459: pure predicates and wake-decision helpers moved out of
 * `TierScheduler` (`runner-wake.md`). Behaviour is unchanged; row 011-460
 * consolidates the per-asker rules into one `RULES` table.
 */

/** Resolves a request's declared `Opens` against `policy`. */
export function resolveOpens(policy: Policy, opens: Opens): readonly CheckRunner[] {
  if (opens === "all") return ALL_RUNNERS;
  if ("group" in opens) return groupRunners(policy, opens.group);
  return fileRunners(policy, opens.files);
}

/** Spec 026 D1: whether runner keying waits for no request under `policy`. */
export function isKeyingDeferred(policy: Policy): boolean {
  return keyingDeferred(policy);
}

/** Spec 026 D14.2: the remote lane is dormant (`RunnerGate.remoteDormant`). */
export function isRemoteDormant(gate: RunnerGate | undefined): boolean {
  return gate?.remoteDormant() ?? false;
}

/**
 * Spec 026 D14.2: runner work waits for a request or a wake: the policy
 * defers the keying (D1), or the remote is dormant. The D2 exit and the
 * listing wait read `isKeyingDeferred` alone.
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
  if (!isRemoteDormant(gate) || isKeyingDeferred(policy)) return false;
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
