import { setTimeout as sleep } from "node:timers/promises";
import type {
  DaemonRequest,
  DaemonResponse,
  ExecBeginOutcome,
  ExecEndOutcome,
} from "../core/types/daemon.js";
import type { Session } from "./hold-life.js";

/*
 * Spec 030 D2.2, D3 (row 030-04): `squeal exec` asks the worktree's daemon
 * where its command runs (`exec-begin`) and tells it when it ended
 * (`exec-end`), each answered at once with a request id and polled until
 * settled. Each ask waits `CLI_SOCKET_TIMEOUT_MS` at most (the session's
 * `ask`); a daemon that does not answer, or answers no such request (a
 * daemon from before 030), is no daemon to place on (D2.3).
 */

/** How often a pending request is asked about. */
export const EXEC_POLL_MS = 100;

/** How long `exec-begin` runs before the wrapper says it still waits. */
export const EXEC_BEGIN_TELL_MS = 5_000;

/** The daemon's answer, or why there is none to place on. */
export type Placed<T> =
  | { readonly outcome: T }
  /** No daemon listens. */
  | { readonly daemon: "none" }
  /** It did not answer in time, answered an error, or did not settle the request. */
  | { readonly daemon: "failed"; readonly why: string };

/** `exec-begin` for the session's token, polled until settled or `signal` aborts. */
export function execBegin(
  session: Session,
  signal: AbortSignal,
  waiting: () => void,
): Promise<Placed<ExecBeginOutcome>> {
  const token = session.held?.token ?? "";
  return remembered<ExecBeginOutcome>(
    session,
    { type: "exec-begin", token },
    (requestId) => ({ type: "exec-begin-status", requestId }),
    "exec-begin",
    signal,
    waiting,
  );
}

/** `exec-end` for the session's token, polled until settled. */
export function execEnd(session: Session): Promise<Placed<ExecEndOutcome>> {
  const token = session.held?.token ?? "";
  return remembered<ExecEndOutcome>(
    session,
    { type: "exec-end", token },
    (requestId) => ({ type: "exec-end-status", requestId }),
    "exec-end",
    undefined,
    () => {},
  );
}

interface Remembered<T> {
  readonly requestId: string;
  readonly settled: boolean;
  readonly outcome: T | null;
  readonly error: string | null;
}

type Failed = Exclude<Placed<never>, { outcome: unknown }>;

async function remembered<T>(
  session: Session,
  request: DaemonRequest,
  status: (requestId: string) => DaemonRequest,
  type: "exec-begin" | "exec-end",
  signal: AbortSignal | undefined,
  waiting: () => void,
): Promise<Placed<T>> {
  const first = await askOnce<T>(session, request, type);
  if (!("answer" in first)) return first;
  const told = performance.now() + EXEC_BEGIN_TELL_MS;
  let saidWaiting = false;
  for (let state = first.answer; ; ) {
    if (state.settled) {
      if (state.outcome !== null) return { outcome: state.outcome };
      return { daemon: "failed", why: state.error ?? `${type} settled without an outcome` };
    }
    if (signal?.aborted === true) return { daemon: "failed", why: "stopped by a signal" };
    if (!saidWaiting && performance.now() >= told) {
      saidWaiting = true;
      waiting();
    }
    await sleep(EXEC_POLL_MS);
    const next = await askOnce<T>(session, status(state.requestId), type);
    if (!("answer" in next)) {
      return next.daemon === "none"
        ? { daemon: "failed", why: `the daemon stopped answering ${type}` }
        : next;
    }
    state = next.answer;
  }
}

async function askOnce<T>(
  session: Session,
  request: DaemonRequest,
  type: string,
): Promise<{ readonly answer: Remembered<T> } | Failed> {
  const root = session.root;
  if (root === null) return { daemon: "none" };
  let answer: DaemonResponse | null;
  try {
    answer = await session.ask(root, request);
  } catch (error) {
    return { daemon: "failed", why: `it did not answer ${type}: ${messageOf(error)}` };
  }
  if (answer === null) return { daemon: "none" };
  if (!answer.ok) return { daemon: "failed", why: answer.error };
  if (answer.type !== type) {
    return { daemon: "failed", why: `it answered ${type} with ${answer.type}` };
  }
  return { answer: answer as unknown as Remembered<T> };
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
