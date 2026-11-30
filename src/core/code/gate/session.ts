import type { NamedPart } from "../../ci/export-check.js";
import type { HostLoad } from "../../retry/load.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import type { RunEstimate } from "./estimate.js";
import type { KeptAt } from "./keep.js";
import type { KeeperDecisions } from "./keep-pass.js";
import type { BudgetTold } from "./plan.js";
import type { BasePolicy } from "./policy.js";
import type { SelectionSummary } from "./prerun.js";
import type { Overrun } from "./progress.js";
import type { GateRunner } from "./report.js";
import type { LogRetention } from "./run-log.js";
import type { GateAdapters } from "./runners.js";
import { runBaseSession } from "./session-base.js";
import { runFilesSession } from "./session-files.js";
import type { WholeProject } from "./setup-selection.js";
import type { ChangedSet, Evidence, TestFileEvidence } from "./types.js";
import type { GateKeying } from "./with-stores.js";

/*
 * Spec 020 (row 020-71): the gate session's public contract. Drivers state
 * their ask, listen to typed events, and receive run evidence; the core owns
 * the sequence of policy, scope, durations, stores, collector and keep.
 */

export type KeepDecided = KeeperDecisions;

export interface GateRunners {
  /** The runs' adapters. */
  readonly gate: GateAdapters;
  /** The keying adapters and observed suffix handed from the CLI. */
  readonly keying: GateKeying;
}

export interface BaseAsk {
  readonly root: AbsolutePath;
  readonly ref: string;
  readonly paths: readonly RelativePath[];
  readonly tests: readonly RelativePath[];
  readonly groups: readonly string[];
  readonly narrow: boolean;
  /** Read by the CLI before, so its setup errors keep their order. */
  readonly parts: readonly NamedPart[];
  readonly budgetSeconds: number;
  readonly rerunStoredFailures: boolean;
  /**
   * Gives the environment the stores' keys and the parts are read under;
   * never swapped. Called once, after the durations store opened and before
   * the collector's options are built, where the old driver read `io.env`
   * (review 0.1.696 B1); never on a refusal before that.
   */
  readonly env: () => NodeJS.ProcessEnv;
  /**
   * Builds the command that runs this check again with `seconds` as its
   * `--timeout`; its words reach the JSON report. Called once, where the
   * collector's options are built: after the base policy is read and the
   * durations store opened, and never on a refusal before that. Building it
   * reads the environment and may read the plugin's files (rows 020-45, 020-46).
   */
  readonly rerunCommand: () => (seconds: number) => string;
  readonly runners: GateRunners;
  /**
   * For tests: the host's load and the chunk size. A reader, called once as
   * the last of the collector's options, where the old driver read them.
   */
  readonly seams?: () => { readonly hostLoad?: () => HostLoad; readonly chunkFiles?: number };
}

export interface FilesAsk {
  readonly root: AbsolutePath;
  readonly files: readonly RelativePath[];
  readonly budgetSeconds: number;
  readonly env?: NodeJS.ProcessEnv;
  readonly tempDir?: AbsolutePath;
  readonly store: boolean;
  readonly rerunFailures: boolean;
  readonly runners: GateRunners;
  /**
   * The kinds the listener owns; absent, every kind of `FilesEvent`. The
   * session gives the collector no callback for `prepare-output`, `run-ended`
   * or `keep-decided` outside it, as the driver gave none without a handler
   * (review 0.1.696 N1). `policy-problem` and `note` are always told.
   */
  readonly hears?: ReadonlySet<FilesEvent["kind"]>;
  /** For tests, as `BaseAsk.seams`: a reader, called once among the collector's options. */
  readonly seams?: () => { readonly hostLoad?: () => HostLoad; readonly chunkFiles?: number };
}

export type GateEvent =
  | { readonly kind: "policy-problem"; readonly commit: string; readonly text: string }
  | { readonly kind: "note"; readonly text: string }
  | { readonly kind: "selected"; readonly summary: SelectionSummary; readonly changed: ChangedSet }
  | {
      readonly kind: "estimated";
      readonly estimates: readonly RunEstimate[];
      readonly leftSeconds: number;
      readonly budget: BudgetTold;
      readonly wholeProjects: readonly WholeProject[];
    }
  | { readonly kind: "prepare-output"; readonly text: string }
  | { readonly kind: "overran"; readonly file: Overrun }
  | { readonly kind: "teardown"; readonly files: readonly RelativePath[] }
  | {
      readonly kind: "run-ended";
      readonly files: readonly {
        readonly ref: TestFileRef;
        readonly evidence: TestFileEvidence;
      }[];
    }
  | { readonly kind: "keep-decided"; readonly so: KeepDecided };

export type BaseEvent = Extract<
  GateEvent,
  {
    kind:
      | "policy-problem"
      | "note"
      | "selected"
      | "estimated"
      | "prepare-output"
      | "overran"
      | "teardown";
  }
>;

export type FilesEvent = Extract<
  GateEvent,
  { kind: "policy-problem" | "note" | "prepare-output" | "run-ended" | "keep-decided" }
>;

export interface BaseRun {
  readonly changed: ChangedSet;
  readonly policy: BasePolicy;
  readonly evidence: Evidence;
  readonly runMs: Partial<Record<GateRunner, number>>;
  readonly logRetention: LogRetention | null;
}

export type BaseOutcome<R> =
  | { readonly refused: string; readonly usage: boolean }
  | { readonly reported: R; keep(): Promise<void> };

export interface FilesRun {
  readonly evidence: Evidence;
  readonly kept?: readonly KeptAt[];
  readonly notKept?: ReadonlyMap<string, string>;
}

/**
 * Runs a `--base` gate session: resolves the merge base, base policy, changed
 * set and scope, collects evidence against the stores, closes the durations
 * store, calls `report`, and only then returns `{ reported, keep }`.
 */
export function gateAtBase<R>(
  ask: BaseAsk,
  listen: (e: BaseEvent) => void,
  report: (run: BaseRun) => R,
): Promise<BaseOutcome<R>> {
  return runBaseSession(ask, listen, report);
}

/**
 * Runs the named test files only, with no diff and no declared input: holds
 * `ask.env` and `ask.tempDir` as `process.env` from before the base policy is
 * read until after the keep, keeps before it resolves, and closes the
 * durations store after the keep.
 */
export function gateFilesAt(ask: FilesAsk, listen: (e: FilesEvent) => void): Promise<FilesRun> {
  return runFilesSession(ask, listen);
}
