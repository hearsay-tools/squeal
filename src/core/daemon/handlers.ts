import type { AbsolutePath, EpochMs, WorktreeId } from "../types/common.js";
import type { DaemonPhase, DaemonResponse } from "../types/daemon.js";
import type { CommitDesk } from "./commit-desk.js";
import { RequestDesk } from "./request-desk.js";
import type { DaemonRequests } from "./requests-port.js";
import { groupRequests, type MainStep } from "./run-group.js";
import type { DaemonHandler } from "./server.js";
import { createSocketState, dispatchSocketRequest, MAX_REQUESTS } from "./socket-requests.js";
import { WriteDesk } from "./write-desk.js";

/**
 * What the socket side needs: the request port's callbacks (row 011-453, design
 * `request-bridge.md`; review 0.1.686: declared once, in `requests-port.ts`), with
 * `requestSlowSuite` and `requestSync` optional here and no `commitAsk` (the
 * socket reaches the commit desk), plus the daemon's identity.
 */
export interface HandlerContext
  extends Omit<DaemonRequests, "commitAsk" | "requestSlowSuite" | "requestSync">,
    Partial<Pick<DaemonRequests, "requestSlowSuite" | "requestSync">> {
  readonly worktreeId: WorktreeId;
  readonly root: AbsolutePath;
  readonly squealVersion: string;
  readonly startedAt: EpochMs;
  /** `DaemonRecord.token`: with the version and start time, its incarnation (task 001-270). */
  readonly token: string;
  readonly phase: () => DaemonPhase;
  /**
   * Row 011-302: the main thread's step that may block it, which a pending
   * `run-group` request's answer names. Absent: none is known.
   */
  readonly mainStep?: () => MainStep | null;
  readonly storeSchema?: number;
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
