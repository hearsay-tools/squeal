import type { RelativePath } from "../../types/common.js";
import { BaseRefError, changedFunctions } from "./changed.js";
import { CollectUsageError } from "./collect.js";
import type { GateEvent } from "./events.js";
import type { GateRunner } from "./report.js";
import { runLogKeeper } from "./run-log.js";
import { timed } from "./run-times.js";
import type { BaseAsk, BaseEvent, BaseOutcome, BaseRun } from "./session.js";
import { orderedStream, runSession, type SessionResult } from "./session-run.js";
import type { ChangedSet } from "./types.js";

/*
 * Spec 020 (rows 020-71, 020-73): body of `gateAtBase`, thin over `runSession`.
 * Owns only what belongs to `--base`: narrowing changed functions, translating
 * base-ref / scope / collector refusals, calling `report` after the durations
 * store closes, and returning `keep` only after `report` returns.
 */

const BASE_KINDS: ReadonlySet<GateEvent["kind"]> = new Set([
  "note",
  "selected",
  "estimated",
  "prepare-output",
  "overran",
  "teardown",
]);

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

/** Runs `gateAtBase` (rows 020-71, 020-73). */
export async function runBaseSession<R>(
  ask: BaseAsk,
  listen: (e: BaseEvent) => void,
  report: (run: BaseRun) => R,
): Promise<BaseOutcome<R>> {
  const emit = orderedStream(listen);
  const durationsMs: Partial<Record<GateRunner, number>> = {};
  const note = (text: string) => emit({ kind: "note", text });
  const logs = runLogKeeper(ask.root, { note });

  let result: SessionResult;
  try {
    result = await runSession({
      root: ask.root,
      ref: ask.ref,
      changed: async (_baseCommit, policy) =>
        narrow(await changedFunctions(ask.root, ask.ref, policy), ask.paths),
      tests: ask.tests,
      groups: ask.groups,
      narrow: ask.narrow,
      useDeclaredInputs: true,
      excludeCoverage: true,
      useObserved: true,
      budgetSeconds: ask.budgetSeconds,
      adapters: timed(ask.runners.gate, durationsMs),
      env: ask.env,
      keying: ask.runners.keying,
      store: true,
      noteStoresOff: true,
      parts: ask.parts,
      rerunFailures: ask.rerunStoredFailures,
      closeDurations: "after-collect",
      kinds: BASE_KINDS,
      listen: (event) => {
        if (event.kind !== "run-ended" && event.kind !== "keep-decided") emit(event);
      },
      rerun: ask.rerunCommand,
      keepLog: logs.keep,
      ...(ask.seams === undefined ? {} : { seams: ask.seams }),
    });
  } catch (error) {
    if (error instanceof BaseRefError) return { refused: `--base ${error.message}`, usage: false };
    throw error;
  }

  if (result.kind === "scope-error") return { refused: result.message, usage: true };
  if (result.kind === "collect-error") {
    const error = result.error instanceof Error ? result.error : new Error(String(result.error));
    return { refused: error.message, usage: error instanceof CollectUsageError };
  }

  let reported: R;
  try {
    reported = report({
      changed: result.changed,
      policy: result.policy,
      evidence: result.evidence,
      runMs: durationsMs,
      logRetention: logs.retention(),
    });
  } catch (error) {
    await result.keep();
    throw error;
  }

  return { reported, keep: result.keep };
}
