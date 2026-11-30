import type { CommitDaemonClient } from "../core/commit-side/client.js";
import { probeDaemon } from "../core/daemon/ensure.js";
import { NARROW_NOT_SUPPORTED } from "../core/daemon/run-group.js";
import type { AbsolutePath, RelativePath } from "../core/types/common.js";
import { DAEMON_SOCKET_TIMEOUT_MS, type RunGroupPathsRequest } from "../core/types/daemon.js";
import { type CommitDaemonStarts, realCommitDaemons } from "./commit-daemon/client.js";
import { daemonSocket } from "./daemon-access.js";
import { takenRequest } from "./run-group.js";
import { joinRequestAt, type RecordedJoins, recordedAt } from "./status-at-join.js";
import { askNow, type NowAsked } from "./status-at-now-ask.js";
import { quietStart, worktreeStops } from "./status-at-start.js";
import { askWithin, socketBound } from "./wait/socket.js";

/*
 * Spec 023 D7.3 (row 023-40; row 023-40c, D7.3 as amended 2026-11-21, the
 * human: "A: daemon owns setup"): the two daemons a `status --at --run`
 * call talks to. The commit side lives in `commit-daemon/client.ts`. The
 * working tree's side: the user's worktree daemon, started as `squeal start`
 * does when none runs, one narrow `run-group-paths` request per group, and
 * the wait of `run <group> --wait`. Every step ends by the bound the call
 * gives. Tests pass their own (`AtDaemons`).
 */

/** One call's daemon requests, as their daemons see them (rows 023-34, 023-36). */
export interface NarrowCall {
  /** The call named its files: they lead the queue. */
  readonly lead: boolean;
}

/** What a request did: taken, recorded and not taken yet, or why not. */
export type Asked = "taken" | "pending" | { readonly problem: string };

/** Review wave-23 B2: `RecordedJoins`, so `--wait` alone joins requests recorded and not taken yet. */
export interface AtDaemons extends RecordedJoins, CommitDaemonClient {
  /** The worktree's own daemon, started when none runs, its start ending by `bound`; `null`, or why none serves. */
  worktree(root: AbsolutePath, bound?: number): Promise<string | null>;
  /**
   * Spec 023 D7.3 as amended 2026-11-22 (review wave-23-third B1): the
   * working tree's side, asked of the daemon of `root` (its `sync`, with
   * `paths` for their readers) by `deadline`; the call keys nothing there.
   */
  now(root: AbsolutePath, paths: readonly RelativePath[], deadline: number): Promise<NowAsked>;
  /** One narrow request of `paths` of `group` to the daemon of `root`. */
  ask(
    root: AbsolutePath,
    group: string,
    paths: readonly RelativePath[],
    deadline: number,
    call: NarrowCall,
  ): Promise<Asked>;
}

/** How the real daemons start; tests give their own. */
export interface DaemonStarts extends CommitDaemonStarts {
  /** The working tree's: `squeal start`'s, quiet (`quietStart`), ending by `bound`, by default. */
  readonly startWorktree?: (root: AbsolutePath, bound: number) => Promise<string | null>;
  /** Where a start's warnings go. */
  readonly note?: (text: string) => void;
}

/** The real daemons, started as `starts` says. */
export function realDaemons(starts: DaemonStarts = {}): AtDaemons {
  const note = starts.note ?? (() => undefined);
  const startWorktree =
    starts.startWorktree ?? ((root: AbsolutePath, bound: number) => quietStart(root, note, bound));
  const sockets = new Map<string, AbsolutePath>();
  const resolveSocket = async (root: AbsolutePath, timeoutMs: number) => {
    const known = sockets.get(root);
    if (known !== undefined) return known;
    const socket = await (starts.socket ?? daemonSocket)(root, timeoutMs);
    sockets.set(root, socket);
    return socket;
  };
  const socketOf = (root: AbsolutePath, deadline: number) =>
    resolveSocket(root, socketBound(deadline));
  const alive = async (root: AbsolutePath) =>
    (await probeDaemon(root, DAEMON_SOCKET_TIMEOUT_MS)).state === "alive";
  return {
    ...realCommitDaemons({ ...starts, socket: resolveSocket }),
    now: askNow,
    async worktree(root, bound = Number.POSITIVE_INFINITY) {
      if (await alive(root)) return null;
      // Review wave-23 S1: the user's stop and command holds stay; nothing is started over them.
      const stopped = await worktreeStops(root);
      if (stopped !== null) return stopped;
      const failed = await startWorktree(root, bound);
      return failed === null ? null : `this worktree's daemon did not start: ${failed}`;
    },
    async ask(root, group, paths, bound, call) {
      // Review wave-23 B1: `bound` is the call's, shared by every request; none gets its own.
      const socketPath = await socketOf(root, bound);
      // Row 023-36 (T3): `at`, so the daemon stops the groups these runs start.
      const request: RunGroupPathsRequest = {
        type: "run-group-paths",
        group,
        paths,
        at: true,
        ...(call.lead ? { lead: true } : {}),
      };
      const first = await askWithin(socketPath, request, bound);
      if (first === null) return { problem: "no daemon answered" };
      if ("unanswered" in first) return { problem: `the daemon did not answer${first.unanswered}` };
      const taken = await takenRequest(socketPath, first, bound, group, NARROW_NOT_SUPPORTED);
      if (typeof taken === "string") return { problem: taken };
      return "pending" in taken ? "pending" : "taken";
    },
    // Review wave-23 B2: `--wait` alone joins requests recorded and not taken yet; it starts nothing.
    // Review wave-23 B1: the join's reads end by the call's deadline too.
    recorded: async (root, deadline) => recordedAt(await socketOf(root, deadline), deadline),
    joinRequest: async (root, request, deadline) =>
      joinRequestAt(await socketOf(root, deadline), request, deadline),
  };
}
