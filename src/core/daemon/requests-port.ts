import type { CommitAskRequest, CommitWakeRequest } from "../types/commit-ask.js";
import type { RelativePath } from "../types/common.js";
import type {
  ExecBeginOutcome,
  ExecEndOutcome,
  RemoteSleepOutcome,
  SyncAnswer,
  SyncRead,
} from "../types/daemon.js";
import type {
  ImportOutcome,
  ImportRequest,
  KeepOutcome,
  KeepRequest,
  SentBatch,
} from "../types/daemon-writes.js";
import type { TestFileRef } from "../types/keys.js";
import type {
  FullSuiteCheckpoint,
  FullSuiteRequest,
  NarrowRunOptions,
} from "../types/scheduler.js";
import { GROUP_NOT_SUPPORTED, type GroupRequested, type Held } from "./run-group.js";
import type { SlowSuiteRequested } from "./run-slow.js";

/*
 * Row 011-453 (card 6, `specifications/011-core/research/request-bridge.md`):
 * the daemon request port between the socket thread and the main thread.
 * `DaemonRequests` carries the request callbacks (same names and signatures
 * as `DeskEvents` had); `PORT_METHODS` classifies every member for the
 * guard and the RPC adapter; `DeskLifecycle` carries non-request callbacks.
 */

/** What the main thread answers: today's `DeskEvents` request members, same names and signatures. */
export interface DaemonRequests {
  readonly onActivity: () => void;
  /** A hook's nudge (task 001-281); absent: a nudge is only activity. */
  readonly onNudge?: () => void;
  /** `squeal retry` stored or withdrew a request (001-368); absent: it waits in the store. */
  readonly requestRetries?: () => Promise<void>;
  /** A named wait's promotion (spec 011 C15); absent: the daemon answers it cannot promote. */
  readonly requestPromotion?: (
    testFiles: readonly TestFileRef[],
    withinMs: number,
    wakeCatchUp?: true,
    selected?: number,
  ) => Promise<void>;
  /** A named wait's focused checks (C15, row 011-145); absent: the daemon answers it cannot focus. */
  readonly requestFocus?: (
    testFiles: readonly TestFileRef[],
    texts: readonly string[],
    withinMs: number,
  ) => Promise<void>;
  readonly requestFullSuite: (request: FullSuiteRequest) => Promise<FullSuiteCheckpoint>;
  readonly requestSlowSuite: () => Promise<SlowSuiteRequested>;
  /**
   * `squeal run <group>` (spec 019 D6); `null` for a group the policy in
   * force does not have. Absent: the daemon answers it cannot run groups.
   * Row 011-302: `held` hears what holds the request until it is taken.
   */
  readonly requestGroup?: (
    group: string,
    held: Held,
    paths?: readonly RelativePath[],
    options?: NarrowRunOptions,
  ) => Promise<GroupRequested | null>;
  /** A `status --wait` reconciliation pass (lessons, defect 30); with `paths`, their readers (row 011-234). */
  readonly requestSync: (paths?: readonly RelativePath[], read?: SyncRead) => Promise<SyncAnswer>;
  readonly onStop: () => void;
  readonly onStepDown: (version: string) => void;
  /**
   * `squeal hold` (row 011-74): the command holds read again; resolves with
   * whether one holds. Absent: the daemon answers that it cannot hold.
   */
  readonly requestHold?: () => Promise<boolean>;
  /** `squeal hold` ended, or `squeal start`: the command holds read again. */
  readonly requestResume?: () => Promise<void>;
  /** Review 0.1.616 B7: `squeal remote sleep`; absent: the daemon has no remote lane to sleep. */
  readonly requestRemoteSleep?: () => Promise<RemoteSleepOutcome>;
  /**
   * Spec 030 D3.1 (row 030-03): `squeal exec`'s command `token` begins;
   * rejects when no command hold of `token` is in the store. Absent: the
   * daemon answers that it runs no exec.
   */
  readonly requestExecBegin?: (token: string) => Promise<ExecBeginOutcome>;
  /** Spec 030 D3.2: the command `token` ended: its remote tree swept, its machine freed. */
  readonly requestExecEnd?: (token: string) => Promise<ExecEndOutcome>;
  /**
   * Row 023-40c (spec 023 D7.3 as amended): a commit daemon's ask; row
   * 023-94: or its wake. Absent: no commit daemon.
   */
  readonly commitAsk?: (request: CommitAskRequest | CommitWakeRequest) => void;
  /**
   * Spec 021 D15 (row 021-16): writes a batch a hook or command sent, in
   * the retried path; rejects with why not. Absent, or without
   * `DeskIdentity.storeSchema`: the daemon answers that it takes no writes.
   */
  readonly requestWrite?: (batch: SentBatch) => Promise<void>;
  /**
   * Spec 021 D15 (row 021-20): imports the export file `squeal import`
   * names, in the retried path. Absent, or without
   * `DeskIdentity.storeSchema`: the daemon answers that it takes no imports.
   */
  readonly requestImport?: (request: ImportRequest) => Promise<ImportOutcome>;
  /**
   * Row 021-20, part two: one try of one write of a file the code gate
   * keeps. Absent, or without `DeskIdentity.storeSchema`: the daemon
   * answers that it takes no kept files.
   */
  readonly requestKeep?: (request: KeepRequest) => Promise<KeepOutcome>;
}

/** What a daemon without `requestExecBegin`/`requestExecEnd` answers (spec 030 D3). */
export const NO_EXEC = "this daemon runs no squeal exec";

/** Every method on the daemon's request port. */
export type PortMethod = keyof DaemonRequests;

/**
 * How a port method crosses the bridge:
 * - `tell`: synchronous, no answer; a throw is reported through `onError`.
 * - `send`: async, no answer awaited; a throw or rejection is swallowed.
 * - `ask`: async, answered with its resolved value or rejection text.
 */
export type PortMethodKind = "tell" | "send" | "ask";

/** Per-method crossing rule in `PORT_METHODS`. */
export type MethodRule =
  | { readonly kind: "tell" }
  | { readonly kind: "send" }
  | { readonly kind: "ask"; readonly missing?: string };

/**
 * Every member of `DaemonRequests`, classified for `guarded()` and the RPC
 * adapter. Optional asks carry the error text the worker answers when the
 * main thread omits that member.
 */
export const PORT_METHODS = {
  onActivity: { kind: "tell" },
  onNudge: { kind: "tell" },
  onStop: { kind: "tell" },
  onStepDown: { kind: "tell" },
  commitAsk: { kind: "tell" },
  requestRetries: { kind: "send" },
  requestPromotion: { kind: "send" },
  requestFocus: { kind: "send" },
  requestResume: { kind: "send" },
  requestFullSuite: { kind: "ask" },
  requestSlowSuite: { kind: "ask" },
  requestSync: { kind: "ask" },
  requestGroup: { kind: "ask", missing: GROUP_NOT_SUPPORTED },
  requestHold: { kind: "ask", missing: "this daemon cannot hold" },
  requestRemoteSleep: { kind: "ask", missing: "this daemon has no remote lane to sleep" },
  requestExecBegin: { kind: "ask", missing: NO_EXEC },
  requestExecEnd: { kind: "ask", missing: NO_EXEC },
  requestWrite: { kind: "ask", missing: "this daemon takes no writes" },
  requestImport: { kind: "ask", missing: "this daemon takes no imports" },
  requestKeep: { kind: "ask", missing: "this daemon takes no kept files" },
} as const satisfies { readonly [M in PortMethod]-?: MethodRule };

/** What the desk reports to the main thread that is not a socket request. */
export interface DeskLifecycle {
  /**
   * Spec 025 D9 (row 025-09): how long a sent write waited between the
   * front desk worker posting it and the main thread taking it, told
   * before `requestWrite`. Served on the main thread, a write never waits.
   */
  readonly onWriteWait?: (waitMs: number) => void;
  /** The worker died after it started listening. */
  readonly onFailure: (error: Error) => void;
  /**
   * One of these events threw; the desk caught it and goes on serving
   * (review wave-13ak, B1). Absent: written to stderr.
   */
  readonly onError?: (error: Error) => void;
}

/** What the front desk hands to the main thread. */
export type DeskEvents = DaemonRequests & DeskLifecycle;
