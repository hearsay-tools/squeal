import { createInputMatcher } from "../../keys/glob.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import { BaseRefError, changedFunctions, mergeBase } from "./changed.js";
import { type CollectOptions, CollectUsageError } from "./collect.js";
import { storedDurations } from "./durations.js";
import { type BasePolicy, loadBasePolicy } from "./policy.js";
import type { GateRunner } from "./report.js";
import { runLogKeeper } from "./run-log.js";
import { timed } from "./run-times.js";
import { resolveScope } from "./scope.js";
import type { BaseAsk, BaseEvent, BaseOutcome, BaseRun } from "./session.js";
import type { WholeProject } from "./setup-selection.js";
import type { ChangedSet } from "./types.js";
import { collectWithStores } from "./with-stores.js";

/*
 * Spec 020 (row 020-71): body of `gateAtBase`. Preserves the exact sequence
 * of `squeal code --base` from `mergeBase` and `loadBasePolicy` through
 * `collectWithStores`, closing the durations store before `report` and
 * returning `keep` only after `report` returns.
 */

/** D1: the paths narrow the changed set to those files or directories; none keeps all. */
export function narrow(changed: ChangedSet, paths: readonly RelativePath[]): ChangedSet {
  if (paths.length === 0) return changed;
  const inside = (path: RelativePath) =>
    paths.some((p) => p === "" || path === p || path.startsWith(`${p}/`));
  const within = ({ path }: { readonly path: RelativePath }) => inside(path);
  return {
    ...changed,
    paths: changed.paths.filter(inside),
    functions: changed.functions.filter(within),
    counted: changed.counted.filter(within),
    inErrors: changed.inErrors.filter(within),
    uncounted: changed.uncounted.filter(within),
    ...(changed.baseCounted === undefined
      ? {}
      : { baseCounted: changed.baseCounted.filter(within) }),
    ...(changed.omitted === undefined ? {} : { omitted: changed.omitted.filter(within) }),
  };
}

/** Runs `gateAtBase` (row 020-71). */
export async function runBaseSession<R>(
  ask: BaseAsk,
  listen: (e: BaseEvent) => void,
  report: (run: BaseRun) => R,
): Promise<BaseOutcome<R>> {
  let listenError: { readonly value: unknown } | null = null;
  const emit = (event: BaseEvent) => {
    try {
      listen(event);
    } catch (error) {
      listenError = { value: error };
      throw error;
    }
  };

  const inventory = await inventoryOf(ask.root, ask.ref, ask.paths, emit, () => listenError);
  if ("error" in inventory) return { refused: inventory.error, usage: false };
  const { changed, policy } = inventory;

  // D14.1: the scope at the base, and `--group`; a name no test group has there is a usage error.
  // Spec 026 D5.2: `--narrow` alone takes every test group unless `gate.groups` names them.
  const scope = resolveScope(policy.scope, ask.groups, ask.narrow);
  if ("error" in scope) return { refused: scope.error, usage: true };

  const durationsMs: Partial<Record<GateRunner, number>> = {};
  // D17: the stored durations, for the estimate and the order.
  const durations = storedDurations(ask.root);
  const note = (text: string) => emit({ kind: "note", text });
  const logs = runLogKeeper(ask.root, { note });
  let whole: readonly WholeProject[] = [];

  const options: CollectOptions = {
    tests: ask.tests,
    budgetSeconds: ask.budgetSeconds,
    adapters: timed(ask.runners.gate, durationsMs),
    note,
    ...fromBase(policy),
    scope,
    ...(ask.narrow ? { narrow: true as const } : {}),
    // D15: a `prepare` command's output goes to stderr.
    output: (text) => emit({ kind: "prepare-output", text }),
    // D14.4: the selection on stderr, after it and before the first run.
    selected: (summary) => {
      whole = summary.wholeProjects ?? [];
      emit({ kind: "selected", summary, changed });
    },
    excluded: createInputMatcher(policy.coverageExclude),
    // D17.1: the estimate on stderr, after the stored lookup and before the first run.
    ...(durations === null ? {} : { durations: durations.of }),
    // Row 026-21: `--narrow` counts stored direct marks and run reads as `run --base` does.
    ...(durations === null ? {} : { observed: durations.observed }),
    estimated: (estimates, leftSeconds, budget) =>
      emit({ kind: "estimated", estimates, leftSeconds, budget, wholeProjects: whole }),
    // Rows 020-45, 020-46: over what is left, one rerun command with a fitted --timeout.
    rerun: ask.rerunCommand,
    // Row 020-43: a file still running past its estimate, named once on stderr.
    overran: (file) => emit({ kind: "overran", file }),
    // #197: a run with a failed or unfinished file keeps its log where a daemon keeps its runs'.
    keepLog: logs.keep,
    // Row 020-50 (#207): the files of each worker Vitest timed out terminating, until its close.
    teardown: (files) => emit({ kind: "teardown", files }),
    ...seams(ask.seams),
  };

  const collected = await collectWithStores(
    ask.root,
    ask.env,
    changed,
    options,
    {
      adapters: ask.runners.keying,
      observedSuffix: ask.runners.observedSuffix ?? "",
    },
    ask.parts,
    ask.rerunStoredFailures,
  )
    .catch((error: unknown) => (error instanceof Error ? error : new Error(String(error))))
    .finally(() => durations?.close());

  if (listenError !== null) {
    if (!(collected instanceof Error)) await collected.keep();
    throw (listenError as { readonly value: unknown }).value;
  }
  // D1: a configured runner that cannot start, or no coverage provider, is a setup error.
  if (collected instanceof Error) {
    return { refused: collected.message, usage: collected instanceof CollectUsageError };
  }

  let reported: R;
  try {
    reported = report({
      changed,
      policy,
      evidence: collected.evidence,
      runMs: durationsMs,
      logRetention: logs.retention(),
    });
  } catch (error) {
    await collected.keep();
    throw error;
  }

  return { reported, keep: collected.keep };
}

/** What a test gives the collector through `seams`: host load (020-54) and chunk size (020-59). */
function seams(given: BaseAsk["seams"]): Pick<CollectOptions, "hostLoad" | "chunkFiles"> {
  if (given === undefined) return {};
  return {
    ...(given.hostLoad === undefined ? {} : { hostLoad: given.hostLoad }),
    ...(given.chunkFiles === undefined ? {} : { chunkFiles: given.chunkFiles }),
  };
}

/** The collector's options read at the base, as the limits are (D6). */
function fromBase(policy: BasePolicy): Pick<CollectOptions, "children" | "inputs" | "prepares"> {
  return {
    // D12.1: how the runs collect.
    children: policy.children,
    // D3.1 (row 020-35): the declared inputs select too, as the daemon re-runs them.
    ...(policy.inputs === undefined ? {} : { inputs: policy.inputs }),
    // D15: the node:test `prepare` commands.
    ...(policy.prepares === undefined ? {} : { prepares: policy.prepares }),
  };
}

/**
 * D2 and D6: the policy at the merge base, its problems told through `emit`,
 * and the changed functions narrowed to `paths`; or why `ref` gives none.
 */
async function inventoryOf(
  root: AbsolutePath,
  ref: string,
  paths: readonly RelativePath[],
  emit: (e: BaseEvent) => void,
  thrownByListen: () => { readonly value: unknown } | null,
): Promise<
  { readonly changed: ChangedSet; readonly policy: BasePolicy } | { readonly error: string }
> {
  try {
    const baseCommit = await mergeBase(root, ref);
    const { policy, problems } = await loadBasePolicy(root, baseCommit);
    for (const text of problems) {
      emit({ kind: "policy-problem", commit: baseCommit, text });
    }
    return { changed: narrow(await changedFunctions(root, ref, policy), paths), policy };
  } catch (error) {
    const listenErr = thrownByListen();
    if (listenErr !== null) throw listenErr.value;
    if (error instanceof BaseRefError) return { error: `--base ${error.message}` };
    throw error;
  }
}
