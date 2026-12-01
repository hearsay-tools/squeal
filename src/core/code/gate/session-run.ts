import type { NamedPart } from "../../ci/export-check.js";
import { createInputMatcher } from "../../keys/glob.js";
import type { HostLoad } from "../../retry/load.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import { mergeBase } from "./changed.js";
import { type CollectOptions, collectEvidence } from "./collect.js";
import { type StoredDurations, storedDurations } from "./durations.js";
import type { GateEvent, GateTell } from "./events.js";
import type { KeptAt } from "./keep.js";
import { type BasePolicy, loadBasePolicy } from "./policy.js";
import type { GateAdapters } from "./runners.js";
import { type GateScope, resolveScope } from "./scope.js";
import type { ChangedSet, Evidence } from "./types.js";
import { type Collected, collectWithStores, type GateKeying } from "./with-stores.js";

/*
 * Spec 020 (row 020-73, card 4): the shared gate session sequence and stream
 * order check behind `gateAtBase` and `gateFilesAt`. Every difference between
 * the two entry points is a named member of `SessionPlan`.
 */

const RANK: Readonly<Partial<Record<GateEvent["kind"], number>>> = {
  selected: 1,
  estimated: 2,
  "prepare-output": 3,
};

/**
 * Passes every event on to `listen` and throws `Error("gate session: <kind> after <kind>")`
 * the first time a ranked kind arrives after a higher-ranked one (`selected` 1,
 * `estimated` 2, `prepare-output` 3; every other kind is unranked).
 */
export function orderedStream<E extends GateEvent>(listen: (event: E) => void): (event: E) => void {
  let highest: { readonly kind: GateEvent["kind"]; readonly rank: number } | null = null;
  return (event) => {
    const rank = RANK[event.kind];
    if (rank !== undefined) {
      if (highest !== null && rank < highest.rank) {
        throw new Error(`gate session: ${event.kind} after ${highest.kind}`);
      }
      if (highest === null || rank > highest.rank) {
        highest = { kind: event.kind, rank };
      }
    }
    listen(event);
  };
}

/** One entry point's plan for `runSession`: every difference is a named member. */
export interface SessionPlan {
  readonly root: AbsolutePath;
  /** Git ref to resolve with `mergeBase` (`ask.ref` for base, `"HEAD"` for files). */
  readonly ref: string;
  /** Builds the changed set from the resolved base commit and base policy. */
  readonly changed: (baseCommit: string, policy: BasePolicy) => ChangedSet | Promise<ChangedSet>;
  /** `--test` or files-only target test files. */
  readonly tests: readonly RelativePath[];
  /** `--group` names passed to `resolveScope`. */
  readonly groups: readonly string[];
  /** Whether `--narrow` is active (passed to `resolveScope` and `CollectOptions`). */
  readonly narrow: boolean;
  /** Whether declared `policy.inputs` widen selection (base: true, files: false). */
  readonly useDeclaredInputs: boolean;
  /** Whether `policy.coverageExclude` filters unloaded paths in `selected`. */
  readonly excludeCoverage: boolean;
  /** Whether stored `observed` sets are passed to the collector (`--narrow` parity). */
  readonly useObserved: boolean;
  readonly budgetSeconds: number;
  readonly adapters: GateAdapters;
  /**
   * Gives the environment the stores are keyed under. Called once, after the
   * durations store opened and before the collector's options are built
   * (`BaseAsk.env`, review 0.1.696 B1); the files entry gives the one it holds.
   */
  readonly env: () => NodeJS.ProcessEnv;
  readonly keying: GateKeying;
  /** Whether to open the local stores (`collectWithStores`) or run the collector alone. */
  readonly store: boolean;
  /**
   * Spec 020 D21 (row 020-76): emit one note when the worktree's policy turns
   * coverage or complexity off, so the stores are not read. Set by the base
   * entry (`gateAtBase`); absent on the files-only entry (`gateFilesAt`).
   */
  readonly noteStoresOff?: boolean;
  readonly parts: readonly NamedPart[];
  readonly rerunFailures: boolean;
  /**
   * When the durations store closes after a run with the stores: `after-collect`
   * (base: before `report`), or `by-caller` (files: the caller closes it through
   * the result's `closeDurations`, after its keep and its kept and not-kept sets).
   * A refusal, a collector error and a run without the stores close it here.
   */
  readonly closeDurations: "after-collect" | "by-caller";
  /** The collector event kinds `listen` owns; work for any other kind is skipped. */
  readonly kinds: ReadonlySet<GateEvent["kind"]>;
  /** Ordered event listener (wrapped with `orderedStream` by the entry point). */
  readonly listen: (event: GateEvent) => void;
  /**
   * Builds the rerun command (`BaseAsk.rerunCommand`). Called once, where the
   * collector's options are built: after the durations store opened (review 0.1.696 B1).
   */
  readonly rerun?: () => (seconds: number) => string;
  readonly keepLog?: CollectOptions["keepLog"];
  /** For tests: a reader, called once as the last of the collector's options. */
  readonly seams?: () => { readonly hostLoad?: () => HostLoad; readonly chunkFiles?: number };
}

export type SessionResult =
  | { readonly kind: "scope-error"; readonly message: string }
  | { readonly kind: "collect-error"; readonly error: unknown }
  | {
      readonly kind: "collected";
      readonly changed: ChangedSet;
      readonly policy: BasePolicy;
      readonly evidence: Evidence;
      readonly kept?: () => readonly KeptAt[];
      readonly notKept?: () => ReadonlyMap<string, string>;
      keep(): Promise<void>;
      /** Closes the durations store when the plan left it to the caller; else nothing is open. */
      closeDurations(): void;
    };

/**
 * Shared gate sequence: resolves the merge base, loads the base policy and
 * emits its problems, builds the changed set, resolves the scope, opens the
 * durations store, builds `CollectOptions`, collects (with or without stores),
 * and closes the durations store at `plan.closeDurations`.
 */
export async function runSession(plan: SessionPlan): Promise<SessionResult> {
  const baseCommit = await mergeBase(plan.root, plan.ref);
  const { policy, problems } = await loadBasePolicy(plan.root, baseCommit);
  for (const text of problems) {
    plan.listen({ kind: "policy-problem", commit: baseCommit, text });
  }
  const changed = await plan.changed(baseCommit, policy);

  const scope = resolveScope(policy.scope, plan.groups, plan.narrow);
  if ("error" in scope) return { kind: "scope-error", message: scope.error };

  const durations = storedDurations(plan.root);
  // The stores' environment first, then the options (the rerun command reads it again), as before.
  const env = plan.env();
  const options = collectOptionsOf(plan, policy, scope, durations);

  if (!plan.store) {
    try {
      const evidence = await collectEvidence(plan.root, changed, options);
      const done = { keep: async () => {}, closeDurations: () => {} };
      return { kind: "collected", changed, policy, evidence, ...done };
    } catch (error) {
      return { kind: "collect-error", error };
    } finally {
      durations?.close();
    }
  }

  let collected: Collected;
  try {
    collected = await collectWithStores(
      plan.root,
      env,
      changed,
      options,
      plan.keying,
      plan.parts,
      plan.rerunFailures,
      plan.noteStoresOff === true,
    );
  } catch (error) {
    durations?.close();
    return { kind: "collect-error", error };
  }

  if (plan.closeDurations === "after-collect") durations?.close();
  return {
    kind: "collected",
    changed,
    policy,
    evidence: collected.evidence,
    kept: collected.kept,
    notKept: collected.notKept,
    keep: collected.keep,
    closeDurations: () => {
      if (plan.closeDurations === "by-caller") durations?.close();
    },
  };
}

function collectOptionsOf(
  plan: SessionPlan,
  policy: BasePolicy,
  scope: GateScope,
  durations: StoredDurations | null,
): CollectOptions {
  const tell: GateTell = { kinds: plan.kinds, to: plan.listen };
  return {
    tests: plan.tests,
    budgetSeconds: plan.budgetSeconds,
    adapters: plan.adapters,
    tell,
    children: policy.children,
    ...(plan.useDeclaredInputs && policy.inputs !== undefined ? { inputs: policy.inputs } : {}),
    ...(policy.prepares === undefined ? {} : { prepares: policy.prepares }),
    scope,
    ...(plan.narrow ? { narrow: true as const } : {}),
    ...(plan.excludeCoverage ? { excluded: createInputMatcher(policy.coverageExclude) } : {}),
    ...(durations === null ? {} : { durations: durations.of }),
    ...(durations === null || !plan.useObserved ? {} : { observed: durations.observed }),
    ...(plan.rerun === undefined ? {} : { rerun: plan.rerun() }),
    ...(plan.keepLog === undefined ? {} : { keepLog: plan.keepLog }),
    ...seamsOf(plan.seams?.()),
  };
}

/** What a test gives the collector through `seams`: host load (020-54) and chunk size (020-59). */
function seamsOf(
  given: ReturnType<NonNullable<SessionPlan["seams"]>> | undefined,
): Pick<CollectOptions, "hostLoad" | "chunkFiles"> {
  if (given === undefined) return {};
  return {
    ...(given.hostLoad === undefined ? {} : { hostLoad: given.hostLoad }),
    ...(given.chunkFiles === undefined ? {} : { chunkFiles: given.chunkFiles }),
  };
}
