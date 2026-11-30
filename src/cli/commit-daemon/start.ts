import { ensureDaemonProcess, probeDaemon } from "../../core/daemon/ensure.js";
import { squealVersion } from "../../core/daemon/version.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { keptCacheCli } from "../../harness/shared/version-copies.js";
import { lockFreed } from "../stop.js";
import { REAL_PORTS, type WaitPorts } from "../wait/socket.js";

/*
 * Spec 023 D7.3 (row 023-40; review wave-23 B1 and S1; row 023-40c, D7.3
 * as amended 2026-11-21): how a call starts the commit daemon. The commit
 * daemon is spawned in its tree (as `squeal start` spawns one) and owns
 * the worktree from its spawn (`ownedByStart`, written by the caller), so
 * the call waits only until it answers on its socket, at most until the
 * call's bound; one that exits first ends the wait at once.
 */

/** At most this long the call waits for a spawned commit daemon to answer, even with a bare `--wait`. */
export const SERVE_WAIT_MS = 60_000;
const SERVE_POLL_MS = 100;

/** A daemon a start left serving, or starting: whether its process still lives, and its pid when spawned. */
export interface Started {
  readonly lives: () => Promise<boolean>;
  /** The spawned process; absent: one already served. */
  readonly pid?: number;
}

/** Starts the commit daemon in `tree`; why not, when it could not. */
export type StartCommit = (tree: AbsolutePath) => Promise<Started | string>;

/** Spawns the commit daemon as `squeal start` spawns one; returns at the spawn, not when it serves. */
export async function spawnCommitDaemon(tree: AbsolutePath): Promise<Started | string> {
  const script = process.argv[1];
  let cli: string | undefined;
  try {
    cli = script === undefined ? undefined : keptCacheCli(script, squealVersion(), process.env);
  } catch (error) {
    return `could not retain the seed runtime: ${String(error)}`;
  }
  const { result, pid, ended } = await ensureDaemonProcess(tree, cli === undefined ? {} : { cli });
  if (result === "unavailable") return `no daemon could be reached or started for ${tree}`;
  if (result === "alive") return lockHolder(tree);
  return { lives: async () => !ended(), ...(pid === null ? {} : { pid }) };
}

/** A daemon that already answers: it lives while its lock is held. */
export function lockHolder(root: AbsolutePath): Started {
  return { lives: async () => (await lockFreed(root, null, 0)).state !== "free" };
}

/**
 * Row 023-40c: waits until the commit daemon `started` answers on the
 * socket of `tree`: `null` then, else why not. One that exits first ends
 * the wait at once; the wait ends at `bound` (the call's), and never later
 * than `SERVE_WAIT_MS` after it began. The daemon owns the worktree from
 * its spawn, so ending the wait leaves nothing unowned.
 */
export async function serveWait(
  tree: AbsolutePath,
  started: Started,
  bound: number,
  ports: Pick<WaitPorts, "now" | "pause"> = REAL_PORTS,
): Promise<string | null> {
  const until = Math.min(ports.now() + SERVE_WAIT_MS, bound);
  for (;;) {
    const left = until - ports.now();
    const probe = await probeDaemon(tree, Math.max(50, Math.min(1_000, left)));
    if (probe.state === "alive") return null;
    if (!(await started.lives())) return `the commit daemon exited before it served ${tree}`;
    if (ports.now() >= until)
      return ports.now() >= bound
        ? `the call's wait ended before the commit daemon in ${tree} answered (starting)`
        : `the commit daemon in ${tree} did not answer in ${SERVE_WAIT_MS / 1000} s`;
    await ports.pause(Math.min(SERVE_POLL_MS, Math.max(0, until - ports.now())));
  }
}
