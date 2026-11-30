import type {
  CommitAskRequest,
  CommitReadResponse,
} from "../types/commit-ask.js";
import type { AbsolutePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";

/*
 * Spec 023 card 3 (row 023-101): the commit daemon client port. Commands
 * build the real client in `src/cli/commit-daemon/` and pass it; tests pass
 * a stand-in (`AtDaemons` extends this port). Types only: `src/core` never
 * imports `src/cli`.
 */

export interface CommitDaemonInput {
  /** The user's worktree: git resolves the commit there. */
  readonly root: AbsolutePath;
  readonly commit: string;
  /** The allow-listed variables the commit worktree's fingerprint covers (D7.1). */
  readonly environment: Readonly<Record<string, string>>;
  /** `daemon.maxCommitDaemons`; absent: the memory-derived default (D7.4). */
  readonly limit?: number;
  /** The checkouts' cache root; `cacheCheckoutsRoot()` by default. */
  readonly cacheRoot?: AbsolutePath;
  /** Tests: how long a new commit waits for a place under the ceiling (10 min by default). */
  readonly placeWaitMs?: number;
  /**
   * Review wave-23 B1, row 023-40c: epoch ms by which every step of the
   * commit side ends (the call's bound); absent or `Infinity` for a bare
   * `--wait`. The checkout lock, the place, the start and the socket wait
   * end by it.
   */
  readonly deadline?: number;
  /** One line to stderr: the "waiting for a place" note, and removal notes. */
  readonly note: (text: string) => void;
}

export interface CommitDaemonClient {
  /** D7.1 to D7.3: the commit worktree at `commit`, its daemon serving it; its tree, or why not. */
  commit(input: CommitDaemonInput): Promise<AbsolutePath | { readonly problem: string }>;
  /** Row 023-40c: one ask of the commit daemon of `tree`; `null`, or why it was not taken. */
  commitAsk(
    tree: AbsolutePath,
    ask: Omit<CommitAskRequest, "type">,
    bound: number,
  ): Promise<string | null>;
  /** Row 023-40c: the setup and the asks of the commit daemon of `tree`; why not, when it gave none. */
  commitRead(
    tree: AbsolutePath,
    owners: readonly string[] | undefined,
    bound: number,
  ): Promise<CommitReadResponse | string>;
  /**
   * Row 023-94: one `commit-wake` of the commit daemon of `tree`: the
   * wake's number, or why it was not taken (a daemon before it refuses
   * the type). Absent: a test's daemons, which never wake one.
   */
  commitWake?(tree: AbsolutePath, bound: number): Promise<number | string>;
  /** `--wait` without `--run`: the commit worktree at the resolved `commit` that serves this environment; `null`: none. */
  find(input: CommitDaemonInput): AbsolutePath | null;
  /** Until none of `files` is pending in the daemon of `root`, or `deadline`; why it ended early. */
  wait(root: AbsolutePath, files: readonly TestFileRef[], deadline: number): Promise<string | null>;
}
