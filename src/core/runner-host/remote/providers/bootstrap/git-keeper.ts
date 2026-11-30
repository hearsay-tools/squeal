import { treeDir } from "../../connect.js";
import type { RemoteMachine } from "../../provider.js";
import type { SshTarget } from "../../ssh.js";
import { ensureGitTree, type GitState, localGitState } from "./git-tree.js";
import type { BootstrapDeadlines } from "./timing.js";

/*
 * Review 0.1.619 B3, shared since spec 029 D2: a `git-bundle` machine keeps
 * its tree's `.git` at the worktree's Git state: at acquire, at each wake,
 * and when a lane asks (`syncGit`) after a commit, a branch switch or a
 * tag here.
 */

/** A machine's `.git`, kept at the worktree's Git state (`RemoteMachine.syncGit`). */
export interface GitKeeper {
  current(): boolean;
  sync(ssh: SshTarget | null, signal?: AbortSignal): Promise<boolean>;
}

export interface GitPlace {
  /** The remote tree's directory (`treeDir`), whose `root` holds `.git`. */
  readonly tree: string;
  /** The worktree here. */
  readonly root: string;
  readonly deadlines: BootstrapDeadlines;
  readonly log: (line: string) => void;
}

/** Where a machine's `.git` is kept: the tree of `root` under `places`. */
export function gitPlace(
  places: RemoteMachine["places"],
  root: string,
  deadlines: BootstrapDeadlines,
  log: (line: string) => void,
): GitPlace {
  return { tree: treeDir(places, root), root, deadlines, log };
}

/**
 * The `.git` of `place.tree`, last found at `reached` (`null`: unknown).
 * Syncs run one at a time; one whose worktree state equals the last one
 * found there makes no SSH call.
 */
export function gitKeeper(place: GitPlace, reached: GitState | null): GitKeeper {
  let found = reached?.key ?? null;
  let here = found;
  let turn: Promise<unknown> = Promise.resolve();
  const current = () => found !== null && here === found;
  const bring = async (ssh: SshTarget | null, signal?: AbortSignal) => {
    here = (await localGitState(place.root).catch(() => null))?.key ?? null;
    if (here === null || ssh === null || current() || signal?.aborted === true) return current();
    try {
      const got = await ensureGitTree(ssh, place.tree, place.root, place.deadlines);
      found = got.kind === "none" ? null : (got.state?.key ?? null);
      if (got.kind === "sent")
        place.log(`${ssh.destination}: git history brought to ${got.commit}`);
      if (got.kind === "none") place.log(`${ssh.destination}: no git history (${got.why})`);
    } catch (error) {
      // What `.git` holds there now is unknown: not current until a sync succeeds.
      found = null;
      place.log(`${ssh.destination}: git history not brought current: ${(error as Error).message}`);
    }
    return current();
  };
  return {
    current,
    sync(ssh, signal) {
      const run = turn.then(() => bring(ssh, signal));
      turn = run.catch(() => {});
      return run.catch(() => false);
    },
  };
}
