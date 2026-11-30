import { readPolicy } from "../../daemon/policy.js";
import type { GateEvent } from "./events.js";
import type { FilesAsk, FilesEvent, FilesRun } from "./session.js";
import { conditionsOutsideKey, effectiveEnvironment, withEnvironment } from "./session-env.js";
import { orderedStream, runSession } from "./session-run.js";
import type { ChangedSet } from "./types.js";

/*
 * Spec 020 (rows 020-72, 020-73, card 4): the files-only gate session's body,
 * thin over `runSession`. Owns only what belongs to files-only runs: the
 * environment allowlist check and hold, and keeping before resolving while
 * closing the durations store after the keep.
 */

/** The collector kinds a handler may be absent for; `note` is always owned (review 0.1.696 N1). */
const OPTIONAL_KINDS = ["prepare-output", "run-ended", "keep-decided"] as const;

/** The collector kinds this call's listener owns: `note`, and each optional kind `ask.hears` holds. */
function kindsOf(hears: FilesAsk["hears"]): ReadonlySet<GateEvent["kind"]> {
  return new Set<GateEvent["kind"]>([
    "note",
    ...OPTIONAL_KINDS.filter((kind) => hears === undefined || hears.has(kind)),
  ]);
}

/**
 * Runs `ask.files` in `ask.root` under one budget, holding `ask.env` /
 * `ask.tempDir` as `process.env` from before the base policy is read until
 * after the keep, emitting progress events synchronously to `listen`, and
 * closing the durations store after the keep.
 */
export async function runFilesSession(
  ask: FilesAsk,
  listen: (e: FilesEvent) => void,
): Promise<FilesRun> {
  const emit = orderedStream(listen);
  const effective = effectiveEnvironment(ask);
  if (effective !== null && ask.store) {
    const allowlist = readPolicy(ask.root).env.allowlist;
    const outside = conditionsOutsideKey(effective, process.env, allowlist);
    if (outside.length > 0) {
      throw new Error(
        `runGateFiles: env sets ${outside.join(", ")} otherwise than this process, outside the key's env.allowlist; a run under it must not store (store: false)`,
      );
    }
  }
  // Rule 8: from here `process.env` is the call's environment, which every step reads.
  return await withEnvironment(effective, () => runFiles(ask, emit, process.env));
}

async function runFiles(
  ask: FilesAsk,
  emit: (e: FilesEvent) => void,
  env: NodeJS.ProcessEnv,
): Promise<FilesRun> {
  const result = await runSession({
    root: ask.root,
    ref: "HEAD",
    changed: (head) => namedOnly(head),
    tests: ask.files,
    groups: [],
    narrow: false,
    useDeclaredInputs: false,
    excludeCoverage: false,
    useObserved: false,
    budgetSeconds: ask.budgetSeconds,
    adapters: ask.runners.gate,
    env: () => env,
    keying: ask.runners.keying,
    store: ask.store,
    parts: [],
    rerunFailures: ask.rerunFailures,
    closeDurations: "by-caller",
    kinds: kindsOf(ask.hears),
    listen: (event) => {
      if (
        event.kind === "policy-problem" ||
        event.kind === "note" ||
        event.kind === "prepare-output" ||
        event.kind === "run-ended" ||
        event.kind === "keep-decided"
      ) {
        emit(event);
      }
    },
    ...(ask.seams === undefined ? {} : { seams: ask.seams }),
  });
  if (result.kind === "scope-error") throw new Error(result.message);
  if (result.kind === "collect-error") throw result.error;
  if (!ask.store) return { evidence: result.evidence };
  try {
    await result.keep();
    const notKept = result.notKept?.();
    const kept = result.kept?.();
    return {
      evidence: result.evidence,
      ...(kept === undefined ? {} : { kept }),
      ...(notKept === undefined ? {} : { notKept }),
    };
  } finally {
    // After the keep and the kept and not-kept sets, as the old driver's `finally` closed it.
    result.closeDurations();
  }
}

/** A changed set with no changed path, so only the `--test` files select (020 D3.1). */
function namedOnly(head: string): ChangedSet {
  return {
    ref: "HEAD",
    baseCommit: head,
    headCommit: head,
    dirty: false,
    paths: [],
    functions: [],
    counted: [],
    inErrors: [],
    uncounted: [],
  };
}
