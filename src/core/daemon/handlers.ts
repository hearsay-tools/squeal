import { randomUUID } from "node:crypto";
import type {
  CommitAskRequest,
  CommitReadRequest,
  CommitWakeRequest,
} from "../types/commit-ask.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type RelativePath,
  type RevisionNumber,
  type WorktreeId,
} from "../types/common.js";
import {
  type DaemonPhase,
  type DaemonRequest,
  type DaemonResponse,
  daemonIncarnation,
  type HoldResponse,
  type PingResponse,
  type RecordedRequest,
  type RemoteSleepOutcome,
  type RemoteSleepResponse,
  type RunAllResponse,
  type RunSlowResponse,
  type SyncAnswer,
  type SyncRead,
  type SyncReaders,
  type SyncResponse,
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
import type { CommitDesk } from "./commit-desk.js";
import { errorResponse, narrowOptionsOf } from "./protocol.js";
import { RequestDesk } from "./request-desk.js";
import { type GroupRequested, groupRequests, type Held, type MainStep } from "./run-group.js";
import { SLOW_NOT_SUPPORTED, type SlowSuiteRequested } from "./run-slow.js";
import type { DaemonHandler } from "./server.js";
import { isNewerVersion } from "./version.js";
import { WriteDesk } from "./write-desk.js";
import {
  type ImportRequests,
  isImportRequest,
  isKeepRequest,
  isWriteRequest,
  type KeepRequests,
} from "./write-protocol.js";

/**
 * `run-all`, `run-slow`, `run-group` and `sync` requests remembered for
 * their status requests; older ones are dropped.
 */
const MAX_REQUESTS = 32;

export interface HandlerContext {
  readonly worktreeId: WorktreeId;
  readonly root: AbsolutePath;
  readonly squealVersion: string;
  readonly startedAt: EpochMs;
  /** `DaemonRecord.token`: with the version and start time, its incarnation (task 001-270). */
  readonly token: string;
  readonly phase: () => DaemonPhase;
  /**
   * Hands a `run --all` to the scheduler once it has started. Never awaited
   * by a handler: the scheduler may be busy with a batch or a runner call.
   */
  readonly requestFullSuite: (request: FullSuiteRequest) => Promise<FullSuiteCheckpoint>;
  /**
   * Hands a `run --slow` to the scheduler (spec 004 D2), like
   * `requestFullSuite`. Absent: this daemon has no slow tier.
   */
  readonly requestSlowSuite?: () => Promise<SlowSuiteRequested>;
  /**
   * Hands a `squeal run <group>` to the scheduler (spec 019 D6), like
   * `requestSlowSuite`; resolves `null` for a group the policy in force
   * does not have. Absent: this daemon cannot run groups.
   */
  readonly requestGroup?: (
    group: string,
    held: Held,
    paths?: readonly RelativePath[],
    options?: NarrowRunOptions,
  ) => Promise<GroupRequested | null>;
  /**
   * Row 011-302: the main thread's step that may block it, which a pending
   * `run-group` request's answer names. Absent: none is known.
   */
  readonly mainStep?: () => MainStep | null;
  /**
   * Runs a reconciliation pass for `status --wait` (lessons, defect 30) and
   * resolves with the worktree's revision once the pass is stored, like
   * `requestFullSuite`. Absent: this daemon answers that it cannot sync.
   * The files a wait holds for are read from the store (task 001-258).
   * With `paths`, it names their readers too (row 011-234).
   */
  readonly requestSync?: (paths?: readonly RelativePath[], read?: SyncRead) => Promise<SyncAnswer>;
  /**
   * `squeal retry` (001-368): the scheduler takes the stored requests that
   * may run now, like `requestFullSuite`, never awaited. Absent: the
   * requests wait in the store for a daemon that takes them.
   */
  readonly requestRetries?: () => Promise<void>;
  /**
   * A named wait's promotion (spec 011 C15), like `requestRetries`, never
   * awaited. Absent: this daemon answers that it cannot promote, and the
   * wait reads only.
   */
  readonly requestPromotion?: (
    testFiles: readonly TestFileRef[],
    withinMs: number,
    wakeCatchUp?: true,
    selected?: number,
  ) => Promise<void>;
  /**
   * A named wait's focused checks (spec 011 C15, row 011-145), like
   * `requestPromotion`, never awaited. Absent: this daemon answers that it
   * cannot focus, and the wait reads as a named wait.
   */
  readonly requestFocus?: (
    testFiles: readonly TestFileRef[],
    texts: readonly string[],
    withinMs: number,
  ) => Promise<void>;
  /** A nudge or a request: the daemon is in use. */
  readonly onActivity: () => void;
  /**
   * A hook's nudge, after `onActivity` (task 001-281): a consumer may have
   * gone idle, so the scheduler plans its waiting slow files now.
   */
  readonly onNudge?: () => void;
  /** Called after the stop answer is built; the shutdown runs after it is sent. */
  readonly onStop: () => void;
  /**
   * A hook at `version`, newer than this daemon, asked it to step down
   * (defect 26). Called after the answer is built, like `onStop`.
   */
  readonly onStepDown: (version: string) => void;
  /**
   * `squeal hold` (spec 011 C9, row 011-74): the scheduler reads the command
   * holds again and cancels what a hold cancels, like `requestSync`;
   * resolves with whether one holds once the tiers it cancelled ended.
   * Absent: this daemon answers that it cannot hold.
   */
  readonly requestHold?: () => Promise<boolean>;
  /** `squeal hold` removed its entry, or `squeal start` all: the scheduler reads them again. Never awaited. */
  readonly requestResume?: () => Promise<void>;
  /**
   * Review 0.1.616 B7: `squeal remote sleep` closes the remote lane's idle
   * channel, then asks its machine to sleep, like `requestHold`. Absent:
   * this daemon answers that it has no remote lane to sleep.
   */
  readonly requestRemoteSleep?: () => Promise<RemoteSleepOutcome>;
  /**
   * Spec 021 D15 (row 021-16): writes a batch a hook or command sent, in
   * the daemon's retried path, with `storeSchema` the `user_version` of its
   * store. Both absent: this daemon answers that it takes no writes, and
   * the client writes the store itself.
   */
  readonly requestWrite?: (batch: SentBatch) => Promise<void>;
  readonly storeSchema?: number;
  /**
   * Spec 021 D15 (row 021-20): imports the export file `squeal import`
   * names, in the daemon's retried path. Absent, or without `storeSchema`:
   * this daemon answers that it takes no imports, and the command writes
   * the store itself.
   */
  readonly requestImport?: (request: ImportRequest) => Promise<ImportOutcome>;
  /**
   * Row 021-20, part two: one try of one write of a file the code gate
   * keeps, in the daemon's retried path. Absent, or without `storeSchema`:
   * this daemon answers that it takes no kept files.
   */
  readonly requestKeep?: (request: KeepRequest) => Promise<KeepOutcome>;
  /**
   * Spec 023 D7.3 as amended (row 023-40c): a commit daemon's asks of
   * `status --at --run`, answered from memory. Absent: this daemon serves
   * no commit worktree.
   */
  readonly commitDesk?: Pick<CommitDesk, "ask" | "read" | "wake">;
}

interface RunAllState {
  checkpoint: FullSuiteCheckpoint | null;
  error: string | null;
}

interface RunSlowState {
  requested: RunSlowResponse["requested"];
  error: string | null;
}

interface SyncState {
  revision: RevisionNumber | null;
  readers: SyncReaders | null;
  error: string | null;
}

interface HoldState {
  holding: boolean | null;
  error: string | null;
}

interface RemoteSleepState {
  outcome: RemoteSleepOutcome | null;
  error: string | null;
}

/**
 * The `ping` answer. Review wave-23 B2: with the narrow requests not taken
 * yet, so a later `status --at --wait` joins them; none: no field.
 */
function pingAnswer(context: HandlerContext, recorded: readonly RecordedRequest[]): PingResponse {
  return {
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "ping",
    pid: process.pid,
    worktreeId: context.worktreeId,
    root: context.root,
    squealVersion: context.squealVersion,
    phase: context.phase(),
    startedAt: context.startedAt,
    ...(recorded.length === 0 ? {} : { recorded }),
  };
}

/**
 * Row 023-40c: a commit daemon's ask or read; row 023-94: or wake. Another
 * daemon says it serves no commit worktree.
 */
function atAnswer(
  context: HandlerContext,
  request: CommitAskRequest | CommitReadRequest | CommitWakeRequest,
): DaemonResponse {
  const desk = context.commitDesk;
  if (desk === undefined) return errorResponse("this daemon serves no commit worktree");
  if (context.phase() === "stopping") return errorResponse("daemon is stopping");
  // D7.2: an ask and a read are activity: the commit daemon does not exit under a waiting call.
  context.onActivity();
  if (request.type === "commit-wake") return desk.wake();
  return request.type === "commit-ask" ? desk.ask(request) : desk.read(request);
}

/**
 * Socket request handlers. Every answer comes from memory, so each one fits
 * the hooks' 100 ms socket budget while a tier runs (spec 001 D9). Review
 * wave 2: "never await scheduler work in the socket handler".
 */
export function createHandlers(context: HandlerContext): DaemonHandler {
  const requests = new Map<string, RunAllState>();
  const slowRequests = new Map<string, RunSlowState>();
  const groups = groupRequests(context.requestGroup, MAX_REQUESTS, context.mainStep);
  const syncRequests = new Map<string, SyncState>();
  const holdRequests = new Map<string, HoldState>();
  const sleepRequests = new Map<string, RemoteSleepState>();
  const { requestWrite, storeSchema } = context;
  const writes =
    requestWrite === undefined || storeSchema === undefined
      ? null
      : new WriteDesk({ worktreeId: context.worktreeId, storeSchema, requestWrite });
  const { requestImport, requestKeep, worktreeId } = context;
  const imports =
    requestImport === undefined || storeSchema === undefined
      ? null
      : new RequestDesk({ type: "import", worktreeId, storeSchema, run: requestImport });
  const keeps =
    requestKeep === undefined || storeSchema === undefined
      ? null
      : new RequestDesk({
          type: "keep",
          worktreeId,
          storeSchema,
          run: requestKeep,
          // Review 0.1.450 B2: a lost answer is asked again by the gate's own id.
          idOf: (request) => request.id,
          remembered: KEEPS_REMEMBERED,
        });
  const runAll = (requestId: string, state: RunAllState): RunAllResponse => {
    const answer = {
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "run-all",
      requestId,
      error: state.error,
    } as const;
    if (state.checkpoint === null) return { ...answer, checkpoint: null };
    // Row 011-325: the id of its covered files beside `owner`, never in the checkpoint's row.
    const { owner, coveredId, ...checkpoint } = state.checkpoint;
    return { ...answer, checkpoint, owner, ...(coveredId === undefined ? {} : { coveredId }) };
  };
  const runSlow = (requestId: string, state: RunSlowState): RunSlowResponse => ({
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "run-slow",
    requestId,
    requested: state.requested,
    error: state.error,
  });
  const sync = (requestId: string, state: SyncState): SyncResponse => ({
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "sync",
    requestId,
    revision: state.revision,
    error: state.error,
    moves: true,
    incarnation: daemonIncarnation(context),
    ...(state.readers === null ? {} : { readers: state.readers }),
  });
  const hold = (requestId: string, state: HoldState): HoldResponse => ({
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "hold",
    requestId,
    settled: state.holding !== null || state.error !== null,
    holding: state.holding,
    error: state.error,
  });

  const remoteSleep = (requestId: string, state: RemoteSleepState): RemoteSleepResponse => ({
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "remote-sleep",
    requestId,
    settled: state.outcome !== null || state.error !== null,
    outcome: state.outcome,
    error: state.error,
  });

  return (request): DaemonResponse => {
    if (isWriteRequest(request)) {
      return writes?.answer(request, context.phase()) ?? errorResponse(NO_WRITES);
    }
    if (isDeskRequest(request)) return deskAnswer(request, { imports, keeps }, context.phase());
    switch (request.type) {
      case "ping":
        return pingAnswer(context, groups.recorded());
      case "nudge":
        context.onActivity();
        context.onNudge?.();
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "nudge" };
      case "retry":
        context.onActivity();
        context.requestRetries?.().catch(() => {});
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "retry" };
      case "run-all": {
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        context.onActivity();
        const requestId = randomUUID();
        const state: RunAllState = { checkpoint: null, error: null };
        remember(requests, requestId, state);
        const full = {
          force: request.force === true,
          observeIgnored: request.observeIgnored === true,
          ...(request.lane === undefined ? {} : { lane: request.lane }),
        };
        context.requestFullSuite(full).then(
          (checkpoint) => {
            state.checkpoint = checkpoint;
          },
          (error: unknown) => {
            state.error = error instanceof Error ? error.message : String(error);
          },
        );
        return runAll(requestId, state);
      }
      case "run-all-status": {
        const state = requests.get(request.requestId);
        if (state === undefined) return errorResponse(`unknown request id ${request.requestId}`);
        return runAll(request.requestId, state);
      }
      case "run-slow": {
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        context.onActivity();
        const requestId = randomUUID();
        const state: RunSlowState = { requested: null, error: null };
        remember(slowRequests, requestId, state);
        const request =
          context.requestSlowSuite?.() ?? Promise.reject(new Error(SLOW_NOT_SUPPORTED));
        request.then(
          (requested) => {
            state.requested = requested;
          },
          (error: unknown) => {
            state.error = error instanceof Error ? error.message : String(error);
          },
        );
        return runSlow(requestId, state);
      }
      case "run-slow-status": {
        const state = slowRequests.get(request.requestId);
        if (state === undefined) return errorResponse(`unknown request id ${request.requestId}`);
        return runSlow(request.requestId, state);
      }
      case "run-group":
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        context.onActivity();
        return groups.start(request.group);
      case "run-group-paths":
        // Row 019-49: a narrow run; a daemon before it answers "unknown request type".
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        context.onActivity();
        // Row 023-34 (review wave-20 B1-B3): the call's identity and whether it leads.
        return groups.start(request.group, request.paths, narrowOptionsOf(request));
      case "run-group-status":
        return (
          groups.status(request.requestId) ??
          errorResponse(`unknown request id ${request.requestId}`)
        );
      // Row 023-34 (T1): it only takes queued files out, so a stopping daemon takes it too.
      case "commit-ask":
      case "commit-read":
      case "commit-wake":
        return atAnswer(context, request);
      case "sync": {
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        if (context.requestSync === undefined) return errorResponse("this daemon cannot sync");
        // A wait (`status --wait`) is use (D10 as amended, task 001-415).
        context.onActivity();
        const requestId = randomUUID();
        const state: SyncState = { revision: null, readers: null, error: null };
        remember(syncRequests, requestId, state);
        context.requestSync(request.paths, request.read).then(
          (answer) => {
            state.revision = answer.revision;
            state.readers = answer.readers ?? null;
          },
          (error: unknown) => {
            state.error = error instanceof Error ? error.message : String(error);
          },
        );
        return sync(requestId, state);
      }
      case "sync-status": {
        const state = syncRequests.get(request.requestId);
        if (state === undefined) return errorResponse(`unknown request id ${request.requestId}`);
        return sync(request.requestId, state);
      }
      case "hold": {
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        if (context.requestHold === undefined) return errorResponse("this daemon cannot hold");
        const requestId = randomUUID();
        const state: HoldState = { holding: null, error: null };
        remember(holdRequests, requestId, state);
        context.requestHold().then(
          (holding) => {
            state.holding = holding;
          },
          (error: unknown) => {
            state.error = error instanceof Error ? error.message : String(error);
          },
        );
        return hold(requestId, state);
      }
      case "hold-status": {
        const state = holdRequests.get(request.requestId);
        if (state === undefined) return errorResponse(`unknown request id ${request.requestId}`);
        return hold(request.requestId, state);
      }
      case "remote-sleep": {
        if (context.phase() === "stopping") return errorResponse("daemon is stopping");
        if (context.requestRemoteSleep === undefined) {
          return errorResponse("this daemon has no remote lane to sleep");
        }
        const requestId = randomUUID();
        const state: RemoteSleepState = { outcome: null, error: null };
        remember(sleepRequests, requestId, state);
        context.requestRemoteSleep().then(
          (outcome) => {
            state.outcome = outcome;
          },
          (error: unknown) => {
            state.error = error instanceof Error ? error.message : String(error);
          },
        );
        return remoteSleep(requestId, state);
      }
      case "remote-sleep-status": {
        const state = sleepRequests.get(request.requestId);
        if (state === undefined) return errorResponse(`unknown request id ${request.requestId}`);
        return remoteSleep(request.requestId, state);
      }
      case "resume":
        if (context.requestResume === undefined) return errorResponse("this daemon cannot hold");
        context.requestResume().catch(() => {});
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "resume" };
      case "promote":
        if (context.requestPromotion === undefined)
          return errorResponse("this daemon cannot promote");
        context.onActivity();
        context
          .requestPromotion(
            request.testFiles,
            request.withinMs,
            request.wakeCatchUp,
            request.selected,
          )
          .catch(() => {});
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "promote" };
      case "focus":
        if (context.requestFocus === undefined) return errorResponse("this daemon cannot focus");
        context.onActivity();
        context.requestFocus(request.testFiles, request.texts, request.withinMs).catch(() => {});
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "focus" };
      case "stop":
        context.onStop();
        return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: "stop" };
      case "step-down": {
        const steppingDown = isNewerVersion(request.version, context.squealVersion);
        if (steppingDown) context.onStepDown(request.version);
        return {
          schemaVersion: PAYLOAD_SCHEMA_VERSION,
          ok: true,
          type: "step-down",
          squealVersion: context.squealVersion,
          steppingDown,
        };
      }
    }
  };
}

const NO_WRITES = "this daemon takes no writes";
/** Row 021-20: an import or a keep request, or how one goes, which a request desk answers. */
function isDeskRequest(request: DaemonRequest): request is ImportRequests | KeepRequests {
  return isImportRequest(request) || isKeepRequest(request);
}

/** Row 021-20: the answer to `request` from its desk, or that this daemon takes none. */
function deskAnswer(
  request: ImportRequests | KeepRequests,
  desks: {
    readonly imports: RequestDesk<"import", ImportRequest, ImportOutcome> | null;
    readonly keeps: RequestDesk<"keep", KeepRequest, KeepOutcome> | null;
  },
  phase: DaemonPhase,
): DaemonResponse {
  const { imports, keeps } = desks;
  if (isImportRequest(request)) {
    if (imports === null) return errorResponse(NO_IMPORTS);
    return request.type === "import"
      ? imports.take(request, phase)
      : imports.status(request.requestId);
  }
  if (keeps === null) return errorResponse(NO_KEEPS);
  return request.type === "keep" ? keeps.take(request, phase) : keeps.status(request.requestId);
}

const NO_IMPORTS = "this daemon takes no imports";
const NO_KEEPS = "this daemon takes no kept files";

/**
 * Keep outcomes remembered for a gate that lost an answer: a gate tries a
 * write about every 0.5 s while the store is busy and asks again within
 * seconds, so this covers a few gates at once over their 30 s bound.
 */
const KEEPS_REMEMBERED = 1_024;

/** Remembers `requestId`; the oldest are dropped past `MAX_REQUESTS`. */
function remember<T>(requests: Map<string, T>, requestId: string, state: T): void {
  requests.set(requestId, state);
  for (const old of requests.keys()) {
    if (requests.size <= MAX_REQUESTS) break;
    requests.delete(old);
  }
}
