import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type {
  DaemonPhase,
  DaemonResponse,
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
import type { CommitDesk } from "./commit-desk.js";
import { RequestDesk } from "./request-desk.js";
import { type GroupRequested, groupRequests, type Held, type MainStep } from "./run-group.js";
import type { SlowSuiteRequested } from "./run-slow.js";
import type { DaemonHandler } from "./server.js";
import { createSocketState, dispatchSocketRequest, MAX_REQUESTS } from "./socket-requests.js";
import { WriteDesk } from "./write-desk.js";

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

/**
 * Keep outcomes remembered for a gate that lost an answer: a gate tries a
 * write about every 0.5 s while the store is busy and asks again within
 * seconds, so this covers a few gates at once over their 30 s bound.
 */
const KEEPS_REMEMBERED = 1_024;

/**
 * Socket request handlers. Every answer comes from memory, so each one fits
 * the hooks' 100 ms socket budget while a tier runs (spec 001 D9). Review
 * wave 2: "never await scheduler work in the socket handler".
 */
export function createHandlers(context: HandlerContext): DaemonHandler {
  const { requestWrite, requestImport, requestKeep, storeSchema, worktreeId } = context;
  const state = createSocketState({
    groups: groupRequests(context.requestGroup, MAX_REQUESTS, context.mainStep),
    writes:
      requestWrite === undefined || storeSchema === undefined
        ? null
        : new WriteDesk({ worktreeId, storeSchema, requestWrite }),
    imports:
      requestImport === undefined || storeSchema === undefined
        ? null
        : new RequestDesk({ type: "import", worktreeId, storeSchema, run: requestImport }),
    keeps:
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
          }),
  });
  return (request): DaemonResponse => dispatchSocketRequest(request, context, state);
}
