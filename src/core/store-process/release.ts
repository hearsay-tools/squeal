import { existsSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { requestDaemon } from "../daemon/client.js";
import { acquireDaemonLock } from "../daemon/lock.js";
import { SMALL_REQUEST_TIMEOUT_MS } from "../delivery/daemon-writer.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import { storeProcessLockPath } from "./paths.js";

/*
 * Spec 021 D22.2 (row 021-36): a relay's last word to the store process
 * when its daemon stops. Review of the rebuild, B1: a store process takes
 * its lock before it serves its socket, so a daemon stopped on purpose
 * while one starts waits a little for that socket instead of leaving it to
 * its grace.
 *
 * Row 021-47: a daemon starts its store process near the end of its own
 * start, and that process needs most of a second to load before it even
 * takes its lock. A daemon stopped on purpose inside that gap found the
 * lock free and no socket, said nothing, and the process then served with
 * no client for its whole grace (five minutes); a test that stopped its
 * daemon at once left one past the end of the CI run (main CI 46519525658,
 * 46565696176, 48756192526; squeal#370 CI 48764008698). The relay that
 * started a process tells it it leaves (SIGUSR2): the process stops once it
 * serves unless a client holds a lease. Review of 0.1.797 B1: the relay
 * itself must not decide that from a missing socket, since the process can
 * serve and another daemon lease it between that check and the signal.
 */

/** How long a leaving relay waits for a starting store process to serve. */
export const STARTING_MS = 2_000;

export interface ReleaseTarget {
  readonly commonDir: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly socketPath: AbsolutePath;
}

/** The store processes this relay started, as their parent knows them (`launchStoreProcess`). */
export interface StartedStoreProcess {
  /** Whether one still runs: its exit not seen yet, so its pid is still that process. */
  running(): boolean;
  /**
   * Tells each one that runs that this daemon leaves (`SIGUSR2`): it stops unless a client
   * holds a lease, at once or once it serves. One that has not loaded its handler yet ends
   * by the signal's default action, before its lock.
   */
  leave(): void;
}

export interface ReleaseOptions {
  /** The store processes the relay started; `null` when it started none. */
  readonly started?: StartedStoreProcess | null;
  readonly startingMs?: number;
}

/** The daemon leaves: its lease ends, and with `leaving` the store process hears it was stopped on purpose. */
export async function release(
  at: ReleaseTarget,
  token: string | null,
  leaving: boolean,
  { started = null, startingMs = STARTING_MS }: ReleaseOptions = {},
): Promise<void> {
  // Also with a lease (review of 0.1.797, round 2): an older one it started may still load
  // after the one it leased stopped. Then as before: a process that holds the lock, another
  // daemon's or this one, still hears the release when it serves.
  if (leaving && started?.running() === true) started.leave();
  if (token === null && leaving) await untilServing(at, startingMs);
  if (token === null && !(leaving && existsSync(at.socketPath))) return;
  const request = {
    type: "release",
    worktreeId: at.worktreeId,
    token: token ?? "-",
    ...(leaving ? { leaving } : {}),
  } as const;
  await requestDaemon(at.socketPath, request, SMALL_REQUEST_TIMEOUT_MS).catch(() => null);
}

/** Waits up to `ms` while a store process holds its lock and has no socket yet. */
async function untilServing(at: ReleaseTarget, ms: number): Promise<void> {
  const lockPath = storeProcessLockPath(at.commonDir, "code");
  const deadline = performance.now() + ms;
  while (!existsSync(at.socketPath) && performance.now() < deadline) {
    const lock = acquireDaemonLock(lockPath);
    lock?.release();
    if (lock !== null) return;
    await sleep(25);
  }
}
