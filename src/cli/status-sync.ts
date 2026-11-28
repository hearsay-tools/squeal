import { setTimeout as sleep } from "node:timers/promises";
import { MAX_LINE_BYTES } from "../core/daemon/protocol.js";
import type { AbsolutePath, RelativePath, RevisionNumber } from "../core/types/common.js";
import type { SyncRead, SyncRequest, SyncResponse } from "../core/types/daemon.js";
import type { TestFileRef } from "../core/types/keys.js";
import { askDaemon, CLI_SOCKET_TIMEOUT_MS, daemonSocket } from "./daemon-access.js";

/**
 * Where a wait's sync stands: `pending` until the daemon stored its pass;
 * `synced` with the revision that holds every change made before the
 * request, the readers of each path it asked for (`readers`, row 011-234;
 * absent when it asked none, or from a daemon before it), and the
 * incarnation of the daemon that answered, which names
 * itself the writer of the re-key moves the wait reads from the store
 * (`incarnation`, task 001-268; `null` from a daemon before it, whose
 * moves no wait trusts), which says nothing of a successor: the wait
 * checks the record's writer and the registered daemon at every read
 * (`movesTrusted`, review waves 13ac and 13ad, B1);
 * `unsupported` when no daemon could sync (none listens, one from before
 * the request, or its pass failed), and the wait falls back to its settle
 * time.
 */
export type SyncState =
  | { readonly state: "pending" }
  | {
      readonly state: "synced";
      readonly revision: RevisionNumber;
      readonly incarnation: string | null;
      readonly readers?: ReadonlyMap<RelativePath, readonly TestFileRef[]>;
    }
  | { readonly state: "unsupported" };

export interface DaemonSync {
  current(): SyncState;
  /** Settles once `current` left `pending`; a stub without it is read at the wait's next poll. */
  readonly answered?: Promise<void>;
  /** Stops asking, and aborts a request on the wire (row 011-344). */
  stop(): void;
}

const UNSUPPORTED: SyncState = { state: "unsupported" };

/**
 * How often a wait's sync asks the daemon whether its pass is stored (task
 * 011-42): a question on the daemon's socket, not a read of the store, so it
 * keeps the 250 ms the wait's store poll gave up, and the wait reads the
 * store as soon as it answers (`pollPause`).
 */
export const SYNC_POLL_MS = 250;

/**
 * Lessons, defect 30: a wait that started right after an edit read the
 * revision before it as quiet, since the edit's revision committed 0.9 to
 * 3.1 s later on a loaded host. Asks the daemon of `root` for a
 * reconciliation pass (`sync`) in the background and polls it every
 * `pollMs` until the pass is stored. A daemon that went away meanwhile is
 * asked again where `daemonSocket` finds one now, a successor included.
 * With `paths`, a named wait's source paths, it asks for their readers too
 * (row 011-234), unless they do not fit in one request line.
 *
 * With `deadline` (a `performance.now()` time), no request waits past it, and
 * none starts after it. The deadline bounds the requests, not `answered`: a
 * sync sleeping between `sync-status` polls settles `unsupported` at its next
 * loop step, after the deadline; the sleep is unref'd and holds no process
 * (review 0.1.487 N1). A request on the wire holds its socket, and so the
 * CLI, until it ends: `stop` aborts it (row 011-344: the named and edit
 * waits' processes ended at the 2 s socket timeout after their outcome).
 */
export function syncDaemon(
  root: AbsolutePath,
  pollMs: number,
  paths: readonly RelativePath[] = [],
  deadline = Number.POSITIVE_INFINITY,
  read: SyncRead = "wait",
): DaemonSync {
  let current: SyncState = { state: "pending" };
  const abort = new AbortController();
  const isStopped = () => abort.signal.aborted;
  const request = syncRequest(paths, read);
  const timeoutMs = () => Math.min(CLI_SOCKET_TIMEOUT_MS, Math.ceil(deadline - performance.now()));
  const answered = (async () => {
    for (;;) {
      const outcome = await syncOnce(root, request, pollMs, isStopped, timeoutMs, abort.signal);
      if (outcome !== "again") return outcome;
    }
  })().then(
    (outcome) => {
      current = outcome;
    },
    () => {
      current = UNSUPPORTED;
    },
  );
  return {
    current: () => current,
    answered,
    stop: () => abort.abort(),
  };
}

/** Row 011-234: the readers a synced daemon named by path; none before, or from a daemon before it. */
export function syncedReaders(
  sync: SyncState,
): ReadonlyMap<RelativePath, readonly TestFileRef[]> | undefined {
  return sync.state === "synced" ? sync.readers : undefined;
}

/**
 * A wait's pause between two reads of the store: `ms`, or less when `sync`
 * is pending and answers first, so the read that decides on its answer is
 * not a poll later (task 011-42: a quiet wait ended a second late).
 */
export async function pollPause(ms: number, sync: DaemonSync | undefined): Promise<void> {
  if (sync?.answered === undefined || sync.current().state !== "pending") {
    await sleep(ms);
    return;
  }
  const abort = new AbortController();
  const timer = sleep(ms, undefined, { signal: abort.signal }).catch(() => {});
  await Promise.race([timer, sync.answered]);
  abort.abort();
}

/**
 * Row 011-234: the sync request, with `paths` when there are some and the
 * line stays within the daemon's bound (`MAX_LINE_BYTES`); else without,
 * and the wait selects by the stored closures.
 */
export function syncRequest(paths: readonly RelativePath[], read: SyncRead = "wait"): SyncRequest {
  // Spec 026 D14.5 (row 026-44, agreed with coordinator 89a1b584): only a snapshot says so.
  const kind = read === "snapshot" ? { read } : {};
  if (paths.length === 0) return { type: "sync", ...kind };
  const request: SyncRequest = { type: "sync", paths, ...kind };
  const fits = Buffer.byteLength(`${JSON.stringify(request)}\n`) <= MAX_LINE_BYTES;
  return fits ? request : { type: "sync", ...kind };
}

/** A stored pass's answer; its readers by path only when it names some (row 011-234). */
function syncedOf(response: SyncResponse, revision: RevisionNumber): SyncState {
  const incarnation = response.moves === true ? (response.incarnation ?? null) : null;
  const synced = { state: "synced", revision, incarnation } as const;
  if (response.readers === undefined) return synced;
  return { ...synced, readers: new Map(Object.entries(response.readers)) };
}

async function syncOnce(
  root: AbsolutePath,
  request: SyncRequest,
  pollMs: number,
  stopped: () => boolean,
  timeoutMs: () => number,
  signal: AbortSignal,
): Promise<SyncState | "again"> {
  // A deadline that passed asks nothing more: the wait it serves has ended.
  const ended = () => stopped() || timeoutMs() <= 0;
  if (ended()) return UNSUPPORTED;
  const socketPath = await daemonSocket(root, timeoutMs(), signal).catch(() => null);
  if (socketPath === null || ended()) return UNSUPPORTED;
  const first = await askDaemon(socketPath, request, timeoutMs(), signal).catch(() => null);
  if (first === null || !first.ok || first.type !== "sync") return UNSUPPORTED;
  let state: SyncResponse = first;
  for (;;) {
    if (state.revision !== null) return syncedOf(state, state.revision);
    if (state.error !== null) return UNSUPPORTED;
    // Unref'd: a wait that ended does not keep the CLI alive for its sync.
    await sleep(pollMs, undefined, { ref: false });
    if (ended()) return UNSUPPORTED;
    // A timeout is asked again; a daemon gone or replaced, which forgot the id, is synced anew.
    const next = await askDaemon(
      socketPath,
      { type: "sync-status", requestId: first.requestId },
      timeoutMs(),
      signal,
    ).catch(() => undefined);
    if (next === undefined) continue;
    if (next === null || !next.ok || next.type !== "sync") return "again";
    state = next;
  }
}
