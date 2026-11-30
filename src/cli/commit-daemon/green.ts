import type { CommitDaemonClient, CommitDaemonInput } from "../../core/commit-side/client.js";
import { readPolicy } from "../../core/daemon/policy.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { AtOptions } from "../status-at.js";
import { realDaemons } from "../status-at-daemons.js";
import { commitAllowlist, environmentOf } from "./environment.js";
import { keptAlive } from "./keep-alive.js";

/**
 * D7.6: the commit daemon the green side reads and runs on, its worktree's input `null` when
 * the budget ended before it was read.
 */
export interface GreenDaemon {
  readonly daemons: CommitDaemonClient;
  readonly commit: CommitDaemonInput | null;
}

/**
 * D7.6: the commit daemon at `head` and its worktree's input (D7.1's fingerprint, D7.4's
 * ceiling); its input `null` when the commit's allowlist is not read by `deadline` (review
 * 0.1.597 B3: an allowlist not read would name another worktree).
 */
export async function greenDaemon(
  root: AbsolutePath,
  head: string,
  env: NodeJS.ProcessEnv,
  note: (text: string) => void,
  options: AtOptions,
  deadline: number,
): Promise<GreenDaemon> {
  const daemons = options.daemons ?? realDaemons({ note });
  const allowlist = await keptAlive(
    commitAllowlist(root, head, deadline - performance.now()),
  ).catch(() => null);
  if (allowlist === null) return { daemons, commit: null };
  const limit = readPolicy(root).daemon.maxCommitDaemons;
  return {
    daemons,
    commit: {
      root,
      commit: head,
      environment: environmentOf(allowlist, env),
      note,
      ...(limit == null ? {} : { limit }),
      ...(options.cacheRoot === undefined ? {} : { cacheRoot: options.cacheRoot }),
      ...(options.placeWaitMs === undefined ? {} : { placeWaitMs: options.placeWaitMs }),
    },
  };
}
