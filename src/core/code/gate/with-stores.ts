import type { NamedPart } from "../../ci/export-check.js";
import { readPolicy } from "../../daemon/policy.js";
import { squealVersion } from "../../daemon/version.js";
import { resolveCommonDir } from "../../fs/git-layout.js";
import type { AbsolutePath } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import type { RunnerAdapter } from "../../types/runner.js";
import { coverageOn } from "../coverage/runtime.js";
import {
  type CollectOptions,
  collectEvidence,
  type GateSources,
  type StoredEvidence,
  type StoresOffReason,
} from "./collect.js";
import { hears, type KeepDecided } from "./events.js";
import type { KeptAt } from "./keep.js";
import type { KeepOptions } from "./keep-pass.js";
import { partsEvidence } from "./parts.js";
import type { PartRefusal } from "./parts-refused.js";
import type { GateAdapters } from "./runners.js";
import { openStored, type StoredFiles } from "./stored.js";
import type { ChangedSet, Evidence, TestFileEvidence } from "./types.js";

/*
 * Spec 020 D11.7 (row 020-07c): what `squeal code --base` reads of the
 * stores, after what it takes from `--parts` (D13.2, row 020-08b). The
 * stores are keyed by the adapters a daemon builds in this worktree
 * (`daemon.ts`). Row 020-51: in a gate run, those are the run's own
 * adapters. When the stores are read, they are built as a daemon builds
 * its own: coverage on with the base's `coverage.children` (the key's
 * marker, D12.5), Vitest observing as policy says (D17.3, so its adapter
 * version names the recorder as a daemon's does), no results cache, the
 * worktree's excludes, node:test projects and `inputs`. So the gate starts
 * one Vitest, not a second one only to key. `daemonAdapters` opens a set
 * of the keys' own when no run opened any (`StoredFiles.keys`).
 */

/**
 * Runner-specific keying inputs handed from the CLI so the core imports no
 * runner folder (row 016-36, row 020-70).
 */
export interface GateKeying {
  readonly adapters: (
    root: AbsolutePath,
    policy: Policy,
    tempDir: AbsolutePath,
  ) => Promise<RunnerAdapter[]>;
  readonly observedSuffix: string;
}

/** D3's evidence, and the step that keeps what its runs completed (D17.5). */
export interface Collected {
  readonly evidence: Evidence;
  /**
   * Writes each file a run completed to the stores at its key, then closes
   * them. Called once, after the report is out (D17.5); it never throws.
   */
  keep(): Promise<void>;
  /**
   * Row 023-18 (D2): after `keep`, why each completed file was not kept, by
   * path; empty when the stores keep nothing at all (coverage off, no store).
   */
  notKept(): ReadonlyMap<string, string>;
  /** Review wave-11 B1: after `keep`, each file written, at the key it was written at. */
  kept(): readonly KeptAt[];
}

/**
 * D3's evidence of `changed`: each selected file `parts` certify taken
 * from them, in the environment the gate's runner has (D13.2), then each
 * with results and a record at its key read from the stores (D11.7), and
 * every other file run, each it completes kept in the stores at its key by
 * `keep` (D17.3, D17.5); how many came from each is told through
 * `options.note`. The keys hold `options.children`, the base's
 * `coverage.children`, so a record collected otherwise is never read. The
 * stores close at `keep`, or before it rejects. Row 020-60: with
 * `rerunFailures`, each failure the stores give runs once more.
 */
export async function collectWithStores(
  root: AbsolutePath,
  env: NodeJS.ProcessEnv,
  changed: ChangedSet,
  options: CollectOptions,
  keying: GateKeying,
  parts: readonly NamedPart[] = [],
  rerunFailures = false,
  noteStoresOff = false,
): Promise<Collected> {
  const hearNote = hears(options.tell, "note");
  const note =
    hearNote === undefined ? () => {} : (text: string) => hearNote({ kind: "note", text });
  const hearDecided = hears(options.tell, "keep-decided");
  const decided =
    hearDecided === undefined
      ? undefined
      : (so: KeepDecided) => hearDecided({ kind: "keep-decided", so });
  const children = options.children === true;
  // Row 020-49 (#205): why the parts did not give each file they hold, for the report.
  const refused: PartRefusal[] = [];
  const fromParts =
    parts.length === 0
      ? undefined
      : partsEvidence({
          root,
          parts,
          changed: changed.paths,
          children,
          // D13.2: the gate's runs see `env`; the allow-list is this worktree's, as `ci record` reads it.
          environment: {
            env,
            allowlist: readPolicy(root).env.allowlist,
            observedSuffix: keying.observedSuffix,
          },
          note,
          refused: (refusal) => refused.push(refusal),
        });
  // Row 020-51: the stores are keyed with the adapters the run opens.
  const opened: RunnerAdapter[] = [];
  const resolved = resolveStored(
    root,
    env,
    note,
    keying,
    children,
    () => opened,
    rerunFailures,
    decided,
  );
  const stored = resolved.kind === "open" ? resolved.stored : null;
  let evidence: Evidence;
  try {
    evidence = await collectEvidence(root, changed, {
      ...options,
      adapters: told(options.adapters, opened),
      ...collectExtras(fromParts, resolved, noteStoresOff),
    });
    if (refused.length > 0) evidence = { ...evidence, refused };
    const selected = evidence.testFiles.length;
    for (const [from, where] of [
      ["parts", "the parts"],
      ["store", "the stores"],
    ] as const) {
      const read = evidence.testFiles.filter((f) => f.from === from).length;
      if (read > 0) note(`${read} of ${selected} selected test files read from ${where}`);
    }
  } catch (error) {
    await stored?.close();
    throw error;
  }
  const keep = async () => {
    try {
      await stored?.flush();
    } finally {
      await stored?.close();
    }
  };
  return {
    evidence,
    keep,
    notKept: () => stored?.notKept() ?? new Map(),
    kept: () => stored?.kept() ?? [],
  };
}

/**
 * `adapters`, each adapter they open pushed to `opened` too (row 020-51).
 * Spec 020 D20 (review 0.1.709 B2): not the adapter of a node:test entry
 * that names a container. The keys take no environment of it and copy no
 * observed row of its project from the main store.
 */
function told(adapters: GateAdapters, opened: RunnerAdapter[]): GateAdapters {
  const tell = (adapter: RunnerAdapter) => {
    opened.push(adapter);
    return adapter;
  };
  return {
    vitest: async (options) => tell(await adapters.vitest(options)),
    nodeTest: async (project, options) => {
      const adapter = await adapters.nodeTest(project, options);
      return project.container === undefined ? tell(adapter) : adapter;
    },
  };
}

/**
 * D13.2's order: each file from the first of `sources` that gives its
 * evidence, the parts before the stores; `null` when none is given.
 */
function inOrder(sources: readonly (StoredEvidence | undefined)[]): StoredEvidence | null {
  const given = sources.filter((s): s is StoredEvidence => s !== undefined);
  if (given.length === 0) return null;
  return async (runner, files, closure, environment) => {
    const found = new Map<TestFileRef, TestFileEvidence>();
    for (const source of given) {
      const left = files.filter((ref) => !found.has(ref));
      if (left.length === 0) break;
      const known = await source(runner, left, closure, environment);
      for (const [ref, evidence] of known) found.set(ref, evidence);
    }
    return found;
  };
}

type StoredResolution =
  | { readonly kind: "open"; readonly stored: StoredFiles }
  | { readonly kind: "off"; readonly reason: StoresOffReason }
  | { readonly kind: "outside" };

function collectExtras(
  fromParts: StoredEvidence | undefined,
  resolved: StoredResolution,
  noteStoresOff: boolean,
): Pick<CollectOptions, "sources" | "storesOff"> {
  const stored = resolved.kind === "open" ? resolved.stored : null;
  const known = inOrder([fromParts, stored?.stored]);
  const sources: GateSources | undefined =
    known === null
      ? undefined
      : {
          stored: known,
          // Spec 026 D5.1 + D17.3: left-out lookup and keep queue travel only with the stores (rule 3).
          ...(stored === null ? {} : { stores: { leftOut: stored.peek, ran: stored.ran } }),
        };
  const storesOff = noteStoresOff && resolved.kind === "off" ? resolved.reason : undefined;
  return {
    ...(sources === undefined ? {} : { sources }),
    ...(storesOff === undefined ? {} : { storesOff }),
  };
}

function resolveStored(
  root: AbsolutePath,
  env: NodeJS.ProcessEnv,
  note: (text: string) => void,
  keying: GateKeying,
  children: boolean,
  runners?: () => readonly RunnerAdapter[],
  rerunFailures = false,
  decided?: KeepOptions["decided"],
): StoredResolution {
  const commonDir = resolveCommonDir(root);
  if (commonDir === null) return { kind: "outside" };
  const worktree = readPolicy(root);
  if (!coverageOn(worktree)) {
    return { kind: "off", reason: worktree.coverage.enabled ? "complexity" : "coverage" };
  }
  const policy: Policy = { ...worktree, coverage: { ...worktree.coverage, children } };
  return {
    kind: "open",
    stored: openStored({
      root,
      commonDir,
      policy,
      squealVersion: squealVersion(),
      env,
      adapters: (tempDir) => keying.adapters(root, policy, tempDir),
      ...(runners === undefined ? {} : { runners }),
      note,
      ...(rerunFailures ? { rerunFailures } : {}),
      ...(decided === undefined ? {} : { decided }),
    }),
  };
}

/**
 * The stores of `root`'s repository, keyed as its daemon keys with
 * `coverage.children` as `children` says, read-only until a run is kept
 * (D17.3); `null` outside a repository, when a store cannot be read as
 * this Squeal's, or when the worktree's policy has coverage off, so no
 * daemon here stores a record and the gate's runs are not its runs. Spec 020 D12.5: the key's coverage marker holds the key, so a
 * branch that turns children on in its own config cannot have its records
 * read where the base keeps them off (the coordinator, request 35b31f66).
 * `runners` gives the adapters the gate's run opened, which key; with
 * none, the keys open the adapters a daemon builds (row 020-51). Row
 * 020-60: `rerunFailures` marks each stored failure to run once more.
 */
export function storedFiles(
  root: AbsolutePath,
  env: NodeJS.ProcessEnv,
  note: (text: string) => void,
  keying: GateKeying,
  children = false,
  runners?: () => readonly RunnerAdapter[],
  rerunFailures = false,
  decided?: KeepOptions["decided"],
): StoredFiles | null {
  const resolved = resolveStored(
    root,
    env,
    note,
    keying,
    children,
    runners,
    rerunFailures,
    decided,
  );
  return resolved.kind === "open" ? resolved.stored : null;
}
