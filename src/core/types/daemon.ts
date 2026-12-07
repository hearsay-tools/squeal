import type {
  CommitAskRequest,
  CommitAskResponse,
  CommitReadRequest,
  CommitReadResponse,
  CommitWakeRequest,
  CommitWakeResponse,
} from "./commit-ask.js";
import type {
  AbsolutePath,
  EpochMs,
  PayloadSchemaVersion,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "./common.js";
import type {
  ImportRequest,
  ImportResponse,
  ImportStatusRequest,
  KeepRequest,
  KeepResponse,
  KeepStatusRequest,
  LeaseRequest,
  LeaseResponse,
  ReleaseRequest,
  ReleaseResponse,
  WriteCancelRequest,
  WriteCancelResponse,
  WriteRequest,
  WriteResponse,
  WriteStatusRequest,
} from "./daemon-writes.js";
import type { TestFileRef } from "./keys.js";
import type { NarrowRun, RefinementStage } from "./scheduler.js";
import type { CheckpointLane, CheckpointRecord, DaemonRecord } from "./store-records.js";

/*
 * The daemon's unix socket. Spec 001 D1: "The unix socket for liveness is
 * `<runtime dir>/squeal-<worktree-hash>.sock`". D9: hooks use "the socket
 * only for liveness and nudges with a 100 ms timeout". D10: "The winner
 * unlinks a stale socket, binds its own, records the path and a heartbeat in
 * the store".
 *
 * Wire format: one JSON request line from the client, one JSON response line
 * from the daemon, then the daemon ends the connection. Every handler answers
 * from memory and never awaits scheduler work, so an answer fits the hooks'
 * 100 ms budget while a tier runs.
 */

/** Hooks' socket budget. Spec 001 D9: "with a 100 ms timeout". */
export const DAEMON_SOCKET_TIMEOUT_MS = 100;

/** Liveness. */
export interface PingRequest {
  readonly type: "ping";
}

/**
 * A hook saw agent activity. Resets the daemon's idle clock; never waits for
 * anything.
 */
export interface NudgeRequest {
  readonly type: "nudge";
}

/**
 * `squeal retry` (spec 001 D6, 001-368) stored a request or withdrew one:
 * the scheduler takes the requests in the store that may run now. Answered
 * at once; the requests themselves live in the store.
 */
export interface RetryRequest {
  readonly type: "retry";
}

/**
 * Spec 001 D5 `squeal run --all [--force]`. Answered at once with a request
 * id; the checkpoint is recorded once the scheduler takes the request, which
 * may wait for a batch or a runner call in flight. Ask for it with
 * `RunAllStatusRequest`.
 */
export interface RunAllRequest {
  readonly type: "run-all";
  readonly force?: boolean;
  /** A warm-up (task 001-307): the checkpoint's runs report the ignored paths each file read. */
  readonly observeIgnored?: boolean;
  /**
   * Only this lane's test files (task 004-61). A daemon from before it reads
   * the request as both lanes; its checkpoint then carries no `lane`.
   */
  readonly lane?: CheckpointLane;
}

/** The checkpoint a `run-all` request created, once the scheduler created it. */
export interface RunAllStatusRequest {
  readonly type: "run-all-status";
  readonly requestId: string;
}

/**
 * Spec 004 D2 `squeal run --slow`: the explicit trigger of the slow tier.
 * Answered at once with a request id, like `run-all`; ask for what the
 * scheduler queued with `RunSlowStatusRequest`.
 */
export interface RunSlowRequest {
  readonly type: "run-slow";
}

/** What a `run-slow` request queued, once the scheduler took it. */
export interface RunSlowStatusRequest {
  readonly type: "run-slow-status";
  readonly requestId: string;
}

/**
 * Spec 019 D6 `squeal run <group>`: the test files of group `group` run now,
 * whatever its moment. Answered at once with a request id, like `run-slow`;
 * ask for what the scheduler queued with `RunGroupStatusRequest`. `run-slow`
 * is this request for the default `slow` group. A daemon from before it
 * answers "unknown request type".
 */
export interface RunGroupRequest {
  readonly type: "run-group";
  readonly group: string;
}

/**
 * Spec 019 D6 "Narrow run" (row 019-49): `squeal run <group> <path>...`,
 * answered as `run-group` is (`RunGroupResponse` with `narrow`) and polled
 * with `run-group-status`. Its own type, so a daemon before it answers
 * "unknown request type" and runs nothing; it never takes it as the whole
 * group. `paths` are relative to the root.
 */
export interface RunGroupPathsRequest {
  readonly type: "run-group-paths";
  readonly group: string;
  readonly paths: readonly RelativePath[];
  /**
   * Spec 023 D4 step 11 (row 023-36, T3): sent by `status --at --run`, so
   * the process groups the runs of `paths` start are stopped when each run
   * ends. A daemon before it ignores it.
   */
  readonly at?: true;
  /** Row 023-34 (B2): the call named its files: they lead every earlier batch. */
  readonly lead?: true;
}

/** What a `run-group` request queued, once the scheduler took it. */
export interface RunGroupStatusRequest {
  readonly type: "run-group-status";
  readonly requestId: string;
}

/**
 * `squeal status --wait` (lessons, defect 30): a reconciliation pass over
 * the worktree, so the revision of an edit made before the request is
 * stored before the wait may end on quiet. Answered at once with a request
 * id, like `run-all`; ask for the revision with `SyncStatusRequest`. A
 * daemon from before this request answers "unknown request type".
 */
export interface SyncRequest {
  readonly type: "sync";
  /**
   * Row 011-234 (005 D2 as amended): a named wait's paths that are not
   * listed test files, relative to the root; the answer names their
   * readers (`SyncAnswer.readers`). Absent: no readers are read. A daemon
   * before it ignores it and answers none.
   */
  readonly paths?: readonly RelativePath[];
  /**
   * Spec 026 D14.5 (row 026-44): whether the request is a snapshot read
   * (`squeal status`, `status <path>`, `status --at`), which never wakes a
   * deferred runner or a dormant remote, or a wait, which may. Absent: a
   * wait, as a CLI before it asks.
   */
  readonly read?: SyncRead;
}

/** Spec 026 D14.5: a `sync` request's kind of read. */
export type SyncRead = "snapshot" | "wait";

/** The revision a `sync` request's pass left, once it was stored. */
export interface SyncStatusRequest {
  readonly type: "sync-status";
  readonly requestId: string;
}

/**
 * Spec 011 C15: a named wait (`status --wait <ms> <path>...`) promotes the
 * test files its paths select by themselves, for `withinMs`, what is left
 * of the wait, on the daemon's own clock. Answered at once; the scheduler
 * reorders its queue when it takes the request. A daemon from before this
 * request answers "unknown request type", and the wait reads only.
 */
export interface PromoteRequest {
  readonly type: "promote";
  readonly testFiles: readonly TestFileRef[];
  readonly withinMs: number;
  /**
   * Row 024-01 (spec 024 D1): the wait's source paths select more files than
   * it promotes, so the daemon ends each lane's wait for catch-up quiet
   * (`BacklogQuiet.endCatchUp`). An older daemon ignores it.
   */
  readonly wakeCatchUp?: true;
  /**
   * Row 011-445: how many test files the wait's paths select for promotion,
   * for the daemon's log line. An older daemon ignores it; absent from an
   * older CLI, the log says the count is unknown.
   */
  readonly selected?: number;
}

/**
 * Spec 011 C15, focused checks (row 011-145): a named wait with `--check`
 * asks the daemon to run first, alone, the checks of each of `testFiles`
 * whose full name holds one of `texts`, for `withinMs`, what is left of the
 * wait. Answered at once, as `promote` is; the daemon keeps no entry for a
 * slow file or one whose runner does not focus. A daemon from before this
 * request answers "unknown request type", and the wait reads as a named wait.
 */
export interface FocusRequest {
  readonly type: "focus";
  readonly testFiles: readonly TestFileRef[];
  /** Literal texts, at least one (`RunOptions.checks`). */
  readonly texts: readonly string[];
  readonly withinMs: number;
}

/** `squeal stop`: answered, then the daemon shuts down (D10 shutdown order). */
export interface StopRequest {
  readonly type: "stop";
}

/**
 * A hook whose Squeal version is newer than the daemon's (lessons, defect
 * 26). A daemon older than `version` answers, cancels its tiers in flight
 * (row 011-31) and exits with reason `superseded`, so the next hook starts a
 * current one; an equal or newer daemon answers and keeps running. The hook
 * sends `stop` after an accepted step-down, and instead of it to a daemon
 * from before this request, which answers "unknown request type".
 */
export interface StepDownRequest {
  readonly type: "step-down";
  /** The hook's Squeal version. */
  readonly version: string;
}

/**
 * `squeal hold` (spec 011 C9, "Holds", row 011-74) added its entry to
 * the `commandHold` row of `meta`: the daemon reads it again, starts no tier
 * while an entry holds, and cancels the tiers in flight whose runner
 * cancels. Answered at once with a request id, like `sync`; ask whether the
 * cancelled tiers ended with `HoldStatusRequest`. A daemon from before this
 * request answers "unknown request type".
 */
export interface HoldRequest {
  readonly type: "hold";
}

/** Whether the tiers a `hold` request cancelled ended. */
export interface HoldStatusRequest {
  readonly type: "hold-status";
  readonly requestId: string;
}

/**
 * `squeal hold` removed its entry, or `squeal start` every entry (row
 * 011-74): the daemon reads the row again, and the queued work starts once
 * no entry holds. Answered at once.
 */
export interface ResumeRequest {
  readonly type: "resume";
}

/**
 * Review 0.1.616 B7 (spec 026 D12.4): `squeal remote sleep` asks the
 * worktree's daemon to close its idle remote channel, then to ask the
 * machine to sleep. Answered at once with a request id, like `hold`; ask
 * how it went with `RemoteSleepStatusRequest`. A daemon from before this
 * request answers "unknown request type".
 */
export interface RemoteSleepRequest {
  readonly type: "remote-sleep";
}

/** How a `remote-sleep` request went. */
export interface RemoteSleepStatusRequest {
  readonly type: "remote-sleep-status";
  readonly requestId: string;
}

/** What a daemon's `remote-sleep` did (B7). */
export type RemoteSleepOutcome =
  /** The channel closed, then the machine was asked to sleep. */
  | { readonly kind: "slept"; readonly provider: string; readonly machine: string }
  /** A run or a connect is on the machine: nothing closed, nothing asked. */
  | {
      readonly kind: "busy";
      readonly provider: string;
      readonly machine: string;
      readonly reason: string;
    }
  /** The machine does not sleep when idle, as a static `ssh` host: nothing to do. */
  | { readonly kind: "always-on"; readonly provider: string; readonly machine: string }
  /** The daemon has no remote lane, or its lane reached no machine yet. */
  | { readonly kind: "none"; readonly reason: string };

/**
 * Spec 030 D3.1 (row 030-03): `squeal exec` borrows the worktree's remote
 * machine for the command whose `commandHold` entry `token` names. The daemon
 * holds its validation, resolves its pool stack without waiting on
 * `whenFull: "wait"`, marks the machine busy for the command, brings the
 * remote tree to the worktree's and marks it dirty. Answered at once with a
 * request id, like `remote-sleep`; ask how it went with
 * `ExecBeginStatusRequest`. A daemon from before this request answers
 * "unknown request type".
 */
export interface ExecBeginRequest {
  readonly type: "exec-begin";
  readonly token: string;
}

/** How an `exec-begin` request went. */
export interface ExecBeginStatusRequest {
  readonly type: "exec-begin-status";
  readonly requestId: string;
}

/**
 * Spec 030 D3.4: the SSH target the command's `ssh` takes, the daemon's
 * shared connection among its `args` when it has one. The provider's own
 * environment for `ssh` is not carried.
 */
export interface ExecSshTarget {
  readonly destination: string;
  readonly args: readonly string[];
  /** The `ssh` program; absent: `ssh` on the CLI's `PATH`. */
  readonly ssh?: string;
}

/** What an `exec-begin` decided (spec 030 D3.1). */
export type ExecBeginOutcome =
  /** The command runs on `machineId` in `treeRoot`, with `envPath` as its `PATH`. */
  | {
      readonly placement: "remote";
      readonly machineId: string;
      /** The pool of the stack it runs on; `null` for a legacy entry's one lane. */
      readonly pool: string | null;
      readonly ssh: ExecSshTarget;
      /** The remote tree's root directory, an absolute path there. */
      readonly treeRoot: string;
      /** The `PATH` the remote host's runs see: the tree's Node and package manager first. */
      readonly envPath: string;
      /** Node on the remote, as `process.version` there. */
      readonly nodeVersion: string;
      /** `process.platform` there. */
      readonly platform: string;
    }
  /** No remote applies (no remote pool, `remote.allowed: false`, a `local` pool bound): run here. */
  | { readonly placement: "local"; readonly reason: string }
  /** The remote cannot take the command now and the stack sends no run here (full, lost). */
  | { readonly placement: "refused"; readonly reason: string };

/**
 * Spec 030 D3.2: the command `token` ended. The daemon sweeps the remote
 * tree while the machine is still busy, closes its channel and frees the
 * machine. Sent before the CLI removes its hold and sends `resume`.
 * Answered at once with a request id; ask with `ExecEndStatusRequest`.
 */
export interface ExecEndRequest {
  readonly type: "exec-end";
  readonly token: string;
}

/** How an `exec-end` request went. */
export interface ExecEndStatusRequest {
  readonly type: "exec-end-status";
  readonly requestId: string;
}

/** What an `exec-end` did (spec 030 D3.2, D4.3). */
export type ExecEndOutcome =
  /** The tree was swept and its `dirty` mark cleared; the machine is free. */
  | { readonly kind: "swept"; readonly deleted: number }
  /** The sweep failed: `dirty` stays for the next attach; the machine is free all the same. */
  | { readonly kind: "sweep-failed"; readonly error: string }
  /** No remote command of `token` was on the machine (never begun, or recovered already). */
  | { readonly kind: "none"; readonly reason: string };

export type DaemonRequest =
  | PingRequest
  | NudgeRequest
  | RetryRequest
  | RunAllRequest
  | RunAllStatusRequest
  | RunSlowRequest
  | RunSlowStatusRequest
  | RunGroupRequest
  | RunGroupPathsRequest
  | RunGroupStatusRequest
  | SyncRequest
  | SyncStatusRequest
  | PromoteRequest
  | FocusRequest
  | StopRequest
  | StepDownRequest
  | HoldRequest
  | HoldStatusRequest
  | ResumeRequest
  | LeaseRequest
  | ReleaseRequest
  | WriteRequest
  | WriteStatusRequest
  | WriteCancelRequest
  | ImportRequest
  | ImportStatusRequest
  | KeepRequest
  | KeepStatusRequest
  | CommitAskRequest
  | CommitReadRequest
  | CommitWakeRequest
  | RemoteSleepRequest
  | RemoteSleepStatusRequest
  | ExecBeginRequest
  | ExecBeginStatusRequest
  | ExecEndRequest
  | ExecEndStatusRequest;

/** Where a daemon is in its life. `starting`: socket bound, scheduler not started yet. */
export type DaemonPhase = "starting" | "ready" | "stopping";

export interface PingResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "ping";
  readonly pid: number;
  readonly worktreeId: WorktreeId;
  readonly root: AbsolutePath;
  readonly squealVersion: string;
  readonly phase: DaemonPhase;
  readonly startedAt: EpochMs;
  /**
   * Spec 023 D7.3 (review wave-23 B2): the `run-group-paths` requests the
   * socket recorded that the scheduler has not taken, failed or answered
   * unknown yet (its startup or a listing still holds them), oldest first;
   * absent when there are none, and from a daemon before it. A later
   * `status --at --wait` joins them by `requestId` (`run-group-status`).
   */
  readonly recorded?: readonly RecordedRequest[];
}

/** Review wave-23 B2: one narrow request recorded and not taken yet, as `PingResponse.recorded` lists it. */
export interface RecordedRequest {
  readonly requestId: string;
  readonly group: string;
  /** The request's paths, relative to the daemon's root, as `RunGroupPathsRequest.paths`. */
  readonly paths: readonly RelativePath[];
}

export interface NudgeResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "nudge";
}

export interface RetryResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "retry";
}

/**
 * State of one `run-all` request. `checkpoint` is `null` until the scheduler
 * recorded it; `error` is set when the request failed.
 */
export interface RunAllResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "run-all";
  readonly requestId: string;
  readonly checkpoint: CheckpointRecord | null;
  readonly error: string | null;
  /**
   * Set with `checkpoint`: the id of the checkpoint whose tiers do the
   * request's work (`FullSuiteCheckpoint.owner`), another one's only when the
   * request joined it. Absent from a daemon before 005-36, whose joins the
   * CLI cannot tell (review wave-3, B4).
   */
  readonly owner?: string;
  /**
   * Row 011-325: set with `checkpoint`, the id of the request's covered
   * files (`readCoveredFiles`). Absent from a daemon before it; a CLI that
   * gets none keeps its own reading of the request's files.
   */
  readonly coveredId?: string;
}

/**
 * State of one `run-slow` request. `requested` is `null` until the scheduler
 * took it: the revision it was taken at and how many slow files it queued
 * (0 when none are declared or all are current). `error` is set when the
 * request failed, for example on a daemon whose scheduler has no slow tier.
 */
export interface RunSlowResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "run-slow";
  readonly requestId: string;
  readonly requested: RequestTaken | null;
  readonly error: string | null;
}

/**
 * What the scheduler did with a `run-slow` or `run-group` request: the
 * revision it was taken at and how many files it queued. `coveredId` (row
 * 011-325): the id of the request's covered files (`readCoveredFiles`);
 * absent from a daemon before it and for a lint group. A CLI that gets
 * none keeps its own reading of the request's files. `installWait` (row
 * 011-324): why it queued nothing while the daemon waits for an install or
 * after a reinstall; absent otherwise and from a daemon before it. A CLI
 * before it ignores the field.
 */
export interface RequestTaken {
  readonly revision: RevisionNumber;
  readonly queued: number;
  readonly coveredId?: string;
  readonly installWait?: string;
}

/**
 * State of one `run-group` request, as `RunSlowResponse` is of a `run-slow`
 * one, for group `group`. `unknown` is set once the scheduler answered that
 * the policy in force has no group of that name; `requested` stays `null`.
 */
export interface RunGroupResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "run-group";
  readonly requestId: string;
  readonly group: string;
  readonly requested: RequestTaken | null;
  readonly unknown: boolean;
  readonly error: string | null;
  /**
   * Row 011-302: what held the request at this answer while the scheduler
   * had not taken it; `null` once taken, failed or unknown. Absent from a
   * daemon before row 011-302.
   */
  readonly holder?: GroupHolder | null;
  /**
   * Row 019-49: what a `run-group-paths` request selected, once the
   * scheduler took it; absent before, and for a whole group's request.
   */
  readonly narrow?: NarrowRun;
}

/**
 * What keeps the daemon from taking a `run-group` request (row 011-302),
 * as the daemon recorded it, with how long it has held at the answer:
 * - `unanswered`: the daemon's main thread has not read the request since
 *   the socket handed it over, `heldMs` ago;
 * - `startup`: the daemon's startup, which every request awaits;
 * - `scheduler`: the scheduler's lock, which one task holds at a time;
 *   `operation` is what it does, in words that follow "has been", `null`
 *   when it named nothing;
 * - `listing`: the scheduler's lock is free while Squeal lists the
 *   worktree's revisions, up to `revision`, which a request waits for
 *   (row 011-397; before it, `unknown`); row 026-32: `stage` is the step
 *   of the runner part, with `done` of `total` test files while it counts
 *   them, all absent before its first step and from a daemon before it;
 * - `unknown`: the main thread read the request and recorded no holder.
 *
 * `step` is a step the main thread said it runs, which may block it (lint
 * keying), with how long it has run; `null` when none runs.
 */
export type GroupHolder = (
  | { readonly kind: "unanswered"; readonly heldMs: number }
  | { readonly kind: "startup"; readonly heldMs: number }
  | { readonly kind: "scheduler"; readonly operation: string | null; readonly heldMs: number }
  | {
      readonly kind: "listing";
      readonly revision: number;
      readonly stage?: RefinementStage;
      readonly done?: number;
      readonly total?: number;
    }
  | { readonly kind: "unknown" }
) & { readonly step: { readonly operation: string; readonly heldMs: number } | null };

/**
 * State of one `sync` request. `revision` is `null` until the pass was
 * stored: the worktree's revision then, which holds every change made before
 * the request. `error` is set when the pass failed. An older CLI's `after`
 * is ignored: with no `rekeyed` in the answer it takes its path for a
 * daemon before task 001-186 (task 001-258).
 */
export interface SyncResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "sync";
  readonly requestId: string;
  readonly revision: RevisionNumber | null;
  readonly error: string | null;
  /**
   * The daemon records the re-key moves a wait reads from the store
   * (the `rekeyedMoves` row, task 001-258). Absent from a daemon before it,
   * whose commits leave that record as it was: the wait then names no
   * files, never ends quiet on them.
   */
  readonly moves?: true;
  /**
   * The answering daemon's incarnation (`daemonIncarnation`), which its
   * ledger names as the writer of those moves (task 001-268). Absent from a
   * daemon before it: the wait cannot tell its moves from another writer's,
   * and names no files.
   */
  readonly incarnation?: string;
  /** Row 011-234: `SyncAnswer.readers`, once `revision` is set; absent before, or when none was asked. */
  readonly readers?: SyncReaders;
}

/** What names a daemon's incarnation (`daemonIncarnation`). */
export type DaemonIdentity = Pick<DaemonRecord, "squealVersion" | "startedAt" | "token">;

/**
 * A daemon's incarnation as its registration row names it: the version, the
 * start time and the start token of the daemon that registered
 * (`DaemonRecord`); `null` with none registered, or with no token (a
 * release before task 001-270), which no wait trusts. Two daemons of one
 * worktree never run at once, so a successor registers another, and its
 * random token tells the two apart even at one start time (a clock set
 * back, review wave 13ae).
 */
export function daemonIncarnation(daemon: DaemonIdentity & { readonly token: string }): string;
export function daemonIncarnation(daemon: DaemonIdentity | null): string | null;
export function daemonIncarnation(daemon: DaemonIdentity | null): string | null {
  if (daemon?.token === undefined) return null;
  return `${daemon.squealVersion}@${daemon.startedAt}#${daemon.token}`;
}

/**
 * The incarnation of the daemon registered on a worktree before this one,
 * read before this one replaces it (task 001-268, as decided by the human):
 * `null` when the worktree has no row, so none ever registered; `undefined`
 * when its identity cannot be read (a release whose clean exit cleared it,
 * no version, or no start token), and a ledger's first commit then takes in
 * what was left.
 */
export function predecessorIncarnation(
  hasRow: boolean,
  last: {
    readonly startedAt: EpochMs;
    readonly squealVersion: string | null;
    readonly token?: string;
  } | null,
): string | null | undefined {
  if (!hasRow) return null;
  if (last === null || last.squealVersion === null) return undefined;
  return daemonIncarnation({ ...last, squealVersion: last.squealVersion }) ?? undefined;
}

/** What a daemon's sync pass left: its revision. */
export interface SyncAnswer {
  readonly revision: RevisionNumber;
  /**
   * Row 011-234 (005 D2 as amended): for each of `SyncRequest.paths`, the
   * test files whose closure in this worktree's key index holds it, read
   * with `revision`; a path no closure holds has none. Absent when no path
   * was asked.
   */
  readonly readers?: SyncReaders;
}

/** Row 011-234: each asked path's readers (`SyncAnswer.readers`), keyed by the path. */
export type SyncReaders = Readonly<Record<string, readonly TestFileRef[]>>;

export interface PromoteResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "promote";
}

export interface FocusResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "focus";
}

export interface StopResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "stop";
}

export interface StepDownResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "step-down";
  /** The daemon's own version. */
  readonly squealVersion: string;
  /** True when the daemon is older than the request's version and exits. */
  readonly steppingDown: boolean;
}

/**
 * State of one `hold` request (row 011-74). `settled` is false until the
 * daemon read the row and the tiers it cancelled ended; then `holding` says
 * whether an entry holds. `error` is set when the request failed.
 */
export interface HoldResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "hold";
  readonly requestId: string;
  readonly settled: boolean;
  readonly holding: boolean | null;
  readonly error: string | null;
}

/** State of one `remote-sleep` request (B7): `settled` once `outcome` or `error` is set. */
export interface RemoteSleepResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "remote-sleep";
  readonly requestId: string;
  readonly settled: boolean;
  readonly outcome: RemoteSleepOutcome | null;
  readonly error: string | null;
}

/** State of one `exec-begin` request (spec 030 D3.1): `settled` once `outcome` or `error` is set. */
export interface ExecBeginResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "exec-begin";
  readonly requestId: string;
  readonly settled: boolean;
  readonly outcome: ExecBeginOutcome | null;
  readonly error: string | null;
}

/** State of one `exec-end` request (spec 030 D3.2): `settled` once `outcome` or `error` is set. */
export interface ExecEndResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "exec-end";
  readonly requestId: string;
  readonly settled: boolean;
  readonly outcome: ExecEndOutcome | null;
  readonly error: string | null;
}

export interface ResumeResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: true;
  readonly type: "resume";
}

/** A request the daemon could not parse or does not know, or a status request for an unknown id. */
export interface DaemonErrorResponse {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly ok: false;
  readonly error: string;
}

export type DaemonResponse =
  | PingResponse
  | NudgeResponse
  | RetryResponse
  | RunAllResponse
  | RunSlowResponse
  | RunGroupResponse
  | SyncResponse
  | PromoteResponse
  | FocusResponse
  | StopResponse
  | StepDownResponse
  | HoldResponse
  | ResumeResponse
  | LeaseResponse
  | ReleaseResponse
  | WriteResponse
  | WriteCancelResponse
  | ImportResponse
  | KeepResponse
  | CommitAskResponse
  | CommitReadResponse
  | CommitWakeResponse
  | RemoteSleepResponse
  | ExecBeginResponse
  | ExecEndResponse
  | DaemonErrorResponse;

/**
 * Result of probing a worktree's socket. `absent`: no socket file
 * (`ENOENT`) or nobody listening (`ECONNREFUSED`), so a hook may spawn a
 * daemon. `unresponsive`: anything else, a timeout included; a hung daemon
 * still holds the lock, so spawning another would only lose.
 */
export type DaemonProbe =
  | { readonly state: "alive"; readonly ping: PingResponse }
  | { readonly state: "absent"; readonly code: "ENOENT" | "ECONNREFUSED" }
  | { readonly state: "unresponsive"; readonly reason: string };

/**
 * What `ensureDaemon` did. Spec 001 D10: "A hook that finds no live socket
 * spawns `squeal daemon <root>` detached [...] and returns without waiting."
 */
export type EnsureDaemonResult = "alive" | "spawned" | "unavailable";

/**
 * Why a daemon process ended. Spec 001 D10: "The daemon exits when its root
 * is deleted, when `<common-dir>/worktrees/<name>` disappears, when the store
 * schema is newer than it understands, or after a configurable idle period
 * with no registered consumers". `lost-lock`: another daemon serves this
 * worktree ("Losers exit").
 */
export type DaemonExitReason =
  | "lost-lock"
  | "not-a-worktree"
  | "store-newer"
  | "store-unusable"
  | "bad-policy"
  | "start-failed"
  | "idle"
  /** Every session that used it is gone: the last unregistered, or its harness process died (defect 24). */
  | "sessions-gone"
  | "root-removed"
  | "worktree-removed"
  | "stop-requested"
  | "signal"
  /** The install went under the running daemon (a reinstall); the next hook starts a fresh one (task 001-113). */
  | "reinstalled"
  /** A hook newer than this daemon asked it to step down; the hook spawned its successor (defect 26, task 001-130). */
  | "superseded"
  /** A successor (`squeal daemon --await-lock`) found the lock still held when its wait ended (task 001-130). */
  | "lock-wait-timed-out"
  /** A commit worktree's daemon reached its cap after its start (spec 023 D7.2, row 023-39). */
  | "lifetime-cap";

export interface DaemonExit {
  readonly reason: DaemonExitReason;
  /** Process exit code: `0` when another daemon serves or nothing is wrong, `1` when this one could not serve. */
  readonly code: 0 | 1;
  readonly message: string;
}
