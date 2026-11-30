import { readPolicy } from "../../daemon/policy.js";
import type { TestFileRef } from "../../types/keys.js";
import { mergeBase } from "./changed.js";
import { collectEvidence } from "./collect.js";
import { storedDurations } from "./durations.js";
import { loadBasePolicy } from "./policy.js";
import { resolveScope } from "./scope.js";
import type { FilesAsk, FilesEvent, FilesRun, KeepDecided } from "./session.js";
import { conditionsOutsideKey, effectiveEnvironment, withEnvironment } from "./session-env.js";
import type { ChangedSet, TestFileEvidence } from "./types.js";
import { collectWithStores } from "./with-stores.js";

/*
 * Spec 020 (row 020-72, card 4): the files-only gate session's body, behind
 * `gateFilesAt` in `session.ts`, which holds its types. Owns the environment
 * hold, base policy, scope, stored durations, store lookup, collection, keep
 * and durations close in today's order, reporting every progress signal
 * through one synchronous event listener.
 */

type Ended = readonly { readonly ref: TestFileRef; readonly evidence: TestFileEvidence }[];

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
  return await withEnvironment(effective, () => runFiles(ask, listen, process.env));
}

async function runFiles(
  ask: FilesAsk,
  listen: (e: FilesEvent) => void,
  env: NodeJS.ProcessEnv,
): Promise<FilesRun> {
  const { root, budgetSeconds } = ask;
  const head = await mergeBase(root, "HEAD");
  // The checkout's own policy, read at its commit as the gate reads the base's (020 D6).
  const { policy, problems } = await loadBasePolicy(root, head);
  for (const problem of problems) listen({ kind: "policy-problem", commit: head, text: problem });
  const scope = resolveScope(policy.scope, []);
  if ("error" in scope) throw new Error(scope.error);
  const durations = storedDurations(root);
  const hears = (kind: FilesEvent["kind"]) => ask.hears === undefined || ask.hears.has(kind);
  const collect = {
    tests: ask.files,
    budgetSeconds,
    adapters: ask.runners.gate,
    note: (text: string) => listen({ kind: "note", text }),
    children: policy.children,
    // Files-only: no `inputs`, so no declared input selects a file (`temp-checkout.md` 5.2).
    ...(policy.prepares === undefined ? {} : { prepares: policy.prepares }),
    scope,
    ...(hears("prepare-output")
      ? { output: (text: string) => listen({ kind: "prepare-output", text }) }
      : {}),
    ...(durations === null ? {} : { durations: durations.of }),
    ...seamsOf(ask.seams?.()),
    ...(hears("run-ended")
      ? { ended: (files: Ended) => listen({ kind: "run-ended", files }) }
      : {}),
    ...(hears("keep-decided")
      ? { decided: (so: KeepDecided) => listen({ kind: "keep-decided", so }) }
      : {}),
  };
  const changed = namedOnly(head);
  try {
    if (!ask.store) {
      const evidence = await collectEvidence(root, changed, collect);
      return { evidence };
    }
    const collected = await collectWithStores(
      root,
      env,
      changed,
      collect,
      ask.runners.keying,
      [],
      ask.rerunFailures,
    );
    await collected.keep();
    const notKept = collected.notKept();
    const kept = collected.kept();
    return { evidence: collected.evidence, kept, notKept };
  } finally {
    durations?.close();
  }
}

/** What a test gives the collector through `seams`: host load (020-54) and chunk size (020-59). */
function seamsOf(given: ReturnType<NonNullable<FilesAsk["seams"]>> | undefined) {
  if (given === undefined) return {};
  return {
    ...(given.hostLoad === undefined ? {} : { hostLoad: given.hostLoad }),
    ...(given.chunkFiles === undefined ? {} : { chunkFiles: given.chunkFiles }),
  };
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
