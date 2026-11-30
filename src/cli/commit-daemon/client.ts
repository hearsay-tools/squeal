import { environmentFingerprint } from "../../core/checkout/commit-places.js";
import { ownedByStart } from "../../core/checkout/commit-setup.js";
import {
  ensureCommitWorktree,
  PLACE_WAIT_MS,
  readCommitWorktree,
} from "../../core/checkout/commit-worktree.js";
import { cacheCheckoutsRoot, gitCheckoutsDir } from "../../core/checkout/location.js";
import { cacheRepositoryDirs, listCheckouts } from "../../core/checkout/sweep.js";
import type { CommitDaemonClient, CommitDaemonInput } from "../../core/commit-side/client.js";
import { probeDaemon } from "../../core/daemon/ensure.js";
import { resolveCommonDir } from "../../core/fs/git-layout.js";
import type { CommitReadRequest, CommitWakeRequest } from "../../core/types/commit-ask.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { DAEMON_SOCKET_TIMEOUT_MS } from "../../core/types/daemon.js";
import { daemonSocket } from "../daemon-access.js";
import { askWithin, socketBound } from "../wait/socket.js";
import { runWait } from "../wait/wait.js";
import { type StartCommit, serveWait, spawnCommitDaemon } from "./start.js";

/*
 * Spec 023 D7.3 (row 023-40; row 023-40c, D7.3 as amended 2026-11-21, the
 * human: "A: daemon owns setup"): the commit daemon client. The commit
 * worktree (`ensureCommitWorktree`, row 023-38) made with no install, its
 * daemon spawned in the tree as `squeal start` spawns one and the owner of
 * the worktree from its spawn (`ownedByStart`), then `commit-ask`,
 * `commit-read`, `commit-wake` and `wait` over its socket. Every step ends
 * by the bound the call gives.
 */

/** How the commit daemon starts; tests give their own. */
export interface CommitDaemonStarts {
  /** The commit daemon's: `spawnCommitDaemon` by default. */
  readonly start?: StartCommit;
  /** Tests: the socket of the daemon of `root`; `daemonSocket` by default. */
  readonly socket?: (root: AbsolutePath, timeoutMs: number) => Promise<AbsolutePath>;
}

/** The real commit daemon client, started as `starts` says. */
export function realCommitDaemons(starts: CommitDaemonStarts = {}): CommitDaemonClient {
  const start = starts.start ?? spawnCommitDaemon;
  const sockets = new Map<string, AbsolutePath>();
  const socketOf = async (root: AbsolutePath, deadline: number) => {
    const known = sockets.get(root);
    if (known !== undefined) return known;
    const socket = await (starts.socket ?? daemonSocket)(root, socketBound(deadline));
    sockets.set(root, socket);
    return socket;
  };
  const alive = async (root: AbsolutePath) =>
    (await probeDaemon(root, DAEMON_SOCKET_TIMEOUT_MS)).state === "alive";
  return {
    async commit(input) {
      const deadline = input.deadline ?? Number.POSITIVE_INFINITY;
      let tree: AbsolutePath;
      try {
        ({ tree } = await ensureCommitWorktree(withinCall(input, deadline)));
      } catch (error) {
        return { problem: notMade(messageOf(error), deadline) };
      }
      if (await alive(tree)) return tree;
      const started = await start(tree);
      if (typeof started === "string")
        return { problem: `the commit daemon did not start: ${started}` };
      // Review wave-23 re-review B1: the spawned process owns the worktree from now on.
      if (started.pid !== undefined) ownedByStart(tree, started.pid);
      const served = await serveWait(tree, started, deadline);
      return served === null ? tree : { problem: served };
    },
    async commitAsk(tree, ask, bound) {
      const answer = await askWithin(
        await socketOf(tree, bound),
        { type: "commit-ask", ...ask },
        bound,
      );
      if (answer === null) return "no daemon answered";
      if ("unanswered" in answer) return `the daemon did not answer${answer.unanswered}`;
      return answer.ok ? null : answer.error;
    },
    async commitRead(tree, owners, bound) {
      const request: CommitReadRequest = {
        type: "commit-read",
        ...(owners === undefined ? {} : { owners }),
      };
      const answer = await askWithin(await socketOf(tree, bound), request, bound);
      if (answer === null) return "no daemon answered";
      if ("unanswered" in answer) return `the daemon did not answer${answer.unanswered}`;
      if (!answer.ok) return answer.error;
      return answer.type === "commit-read" ? answer : "the daemon reads no asks (an older Squeal)";
    },
    find: findCommitWorktree,
    async commitWake(tree, bound) {
      const request: CommitWakeRequest = { type: "commit-wake" };
      const answer = await askWithin(await socketOf(tree, bound), request, bound);
      if (answer === null) return "no daemon answered";
      if ("unanswered" in answer) return `the daemon did not answer${answer.unanswered}`;
      if (!answer.ok) return answer.error;
      return answer.type === "commit-wake"
        ? answer.wake
        : "the daemon takes no wake (an older Squeal)";
    },
    async wait(root, files, deadline) {
      const socketPath = await socketOf(root, deadline);
      const list = { kind: "list", files } as const;
      const outcome = await runWait({ wait: "group", root, socketPath, deadline, files: list });
      if (outcome.kind === "ended" || outcome.kind === "deadline") return null;
      if (outcome.kind === "on-hold") return "the worktree is on hold";
      if (outcome.kind === "stopped") return "the daemon stopped";
      return outcome.unavailable;
    },
  };
}

/** D7.1: the commit worktree of this repository at `input.commit` (resolved) for this environment. */
export function findCommitWorktree(input: CommitDaemonInput): AbsolutePath | null {
  const commonDir = resolveCommonDir(input.root);
  if (commonDir === null) return null;
  const fingerprint = environmentFingerprint(input.environment);
  const cacheRoot = input.cacheRoot ?? cacheCheckoutsRoot();
  const found = listCheckouts([...cacheRepositoryDirs(cacheRoot), gitCheckoutsDir(commonDir)]).find(
    (c) =>
      c.marker?.fingerprint === fingerprint &&
      c.marker.commit === input.commit &&
      c.marker.commonDir === commonDir &&
      readCommitWorktree(c.tree) !== null,
  );
  return found?.tree ?? null;
}

/**
 * Review wave-23 B1, row 023-40c: `ensureCommitWorktree`'s options within
 * the call's bound: no install (the daemon installs), the checkout lock
 * and a place under the ceiling waited for at most until `deadline`. A
 * place not free by then is given up with no worktree made.
 */
function withinCall(input: CommitDaemonInput, deadline: number) {
  const left = () => Math.max(0, deadline - Date.now());
  return {
    root: input.root,
    commit: input.commit,
    environment: input.environment,
    note: input.note,
    installs: false,
    placeWaitMs: Math.min(input.placeWaitMs ?? PLACE_WAIT_MS, left()),
    // Review wave-23-third B1: the package store's query and git's worktree steps end by it too.
    ...(Number.isFinite(deadline) ? { lockWaitMs: left(), deadline } : {}),
    ...(input.limit === undefined ? {} : { limit: input.limit }),
    ...(input.cacheRoot === undefined ? {} : { cacheRoot: input.cacheRoot }),
  };
}

/** Why no commit worktree serves: with the call's wait over, while it waited for what. */
function notMade(message: string, deadline: number): string {
  if (Date.now() < deadline) return `the commit worktree could not be made: ${message}`;
  const place = /^(waiting for a place: [^;]*?)(?:; one frees[^;]*)?; gave up after \d+ s$/.exec(
    message,
  );
  if (place !== null)
    return `the call's wait ended before a commit worktree was free (${place[1]})`;
  return `the call's wait ended while its commit worktree was made: ${message} (starting)`;
}

function messageOf(error: unknown): string {
  return (error instanceof Error ? error.message : String(error)).trim().replace(/^squeal: /, "");
}
