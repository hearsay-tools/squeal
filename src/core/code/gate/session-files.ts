import { readPolicy } from "../../daemon/policy.js";
import type { HostLoad } from "../../retry/load.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import type { RunnerAdapter } from "../../types/runner.js";
import { mergeBase } from "./changed.js";
import { collectEvidence } from "./collect.js";
import { storedDurations } from "./durations.js";
import type { KeptAt } from "./keep.js";
import type { KeeperDecisions } from "./keep-pass.js";
import { loadBasePolicy } from "./policy.js";
import type { GateAdapters } from "./runners.js";
import { resolveScope } from "./scope.js";
import { conditionsOutsideKey, effectiveEnvironment, withEnvironment } from "./session-env.js";
import type { ChangedSet, Evidence, TestFileEvidence } from "./types.js";
import { collectWithStores } from "./with-stores.js";

/*
 * Spec 020 (row 020-72, card 4): the files-only gate session entry point.
 * Owns the environment hold, base policy, scope, stored durations, store
 * lookup, collection, keep and durations close in today's order, reporting
 * every progress signal through one synchronous event listener.
 */

/** What the keeper decided so far (`keep-decided` payload). */
export type KeepDecided = KeeperDecisions;

/** The runner adapters and daemon-equivalent keyers supplied by the CLI. */
export interface GateRunners {
  readonly gate: GateAdapters;
  readonly keying: (
    root: AbsolutePath,
    policy: Policy,
    tempDir: AbsolutePath,
  ) => Promise<RunnerAdapter[]>;
}

/** What `gateFilesAt` runs, and under which environment and store policy. */
export interface FilesAsk {
  readonly root: AbsolutePath;
  readonly files: readonly RelativePath[];
  readonly budgetSeconds: number;
  readonly env?: NodeJS.ProcessEnv;
  readonly tempDir?: AbsolutePath;
  readonly store: boolean;
  readonly rerunFailures: boolean;
  readonly runners: GateRunners;
  readonly seams?: { hostLoad?: () => HostLoad; chunkFiles?: number };
}

/** The gate event kinds used by the files-only session entry point. */
export type GateEvent =
  | { kind: "policy-problem"; commit: string; text: string }
  | { kind: "note"; text: string }
  | { kind: "prepare-output"; text: string }
  | { kind: "run-ended"; files: readonly { ref: TestFileRef; evidence: TestFileEvidence }[] }
  | { kind: "keep-decided"; so: KeepDecided };

/** Closed event union emitted by `gateFilesAt` (never `selected`, `estimated`, `overran`, `teardown`). */
export type FilesEvent = Extract<
  GateEvent,
  { kind: "policy-problem" | "note" | "prepare-output" | "run-ended" | "keep-decided" }
>;

/** Result of a files-only gate session; `kept` and `notKept` are absent when `store: false`. */
export interface FilesRun {
  readonly evidence: Evidence;
  readonly kept?: readonly KeptAt[];
  readonly notKept?: ReadonlyMap<string, string>;
}

/**
 * Runs `ask.files` in `ask.root` under one budget, holding `ask.env` /
 * `ask.tempDir` as `process.env` from before the base policy is read until
 * after the keep, emitting progress events synchronously to `listen`, and
 * closing the durations store after the keep.
 */
export async function gateFilesAt(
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
  const collect = {
    tests: ask.files,
    budgetSeconds,
    adapters: ask.runners.gate,
    note: (text: string) => listen({ kind: "note", text }),
    children: policy.children,
    // Files-only: no `inputs`, so no declared input selects a file (`temp-checkout.md` 5.2).
    ...(policy.prepares === undefined ? {} : { prepares: policy.prepares }),
    scope,
    output: (text: string) => listen({ kind: "prepare-output", text }),
    ...(durations === null ? {} : { durations: durations.of }),
    ...(ask.seams?.hostLoad === undefined ? {} : { hostLoad: ask.seams.hostLoad }),
    ...(ask.seams?.chunkFiles === undefined ? {} : { chunkFiles: ask.seams.chunkFiles }),
    ended: (files: readonly { readonly ref: TestFileRef; readonly evidence: TestFileEvidence }[]) =>
      listen({ kind: "run-ended", files }),
    decided: (so: KeepDecided) => listen({ kind: "keep-decided", so }),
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
      { adapters: ask.runners.keying, observedSuffix: "" },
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
