import { existsSync } from "node:fs";
import { join } from "node:path";
import type { KeyedFile } from "../commit/at-keys-checkout.js";
import { type HeldTree, heldAt } from "../commit/held.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { FileHash } from "../types/keys.js";

/** Inputs to `notHeld`, naming the differences between the calls and the commit daemon. */
export interface NotHeldInput {
  /** Paths the commit holds (blobs and paths through tracked symlinks). */
  readonly atCommit: Pick<HeldTree, "has">;
  /** The checkout or commit-daemon worktree to check on disk. */
  readonly tree: AbsolutePath;
  /** Paths a proof side wrote into `tree` on purpose (row 023-08). */
  readonly copied?: ReadonlySet<RelativePath> | undefined;
  /** Daemon rule (row 023-64): a folder read held when `tree` lists only the commit's names. */
  readonly listed?: ((path: RelativePath) => boolean) | undefined;
  /** The caller's worktree and what it holds at its `HEAD` (generated inputs count). */
  readonly caller?:
    | {
        readonly root: AbsolutePath;
        readonly atHead: Pick<HeldTree, "has">;
      }
    | undefined;
}

/**
 * D4.9 (row 023-103): whether `path` is one git does not hold at the commit
 * and that is there to read: in `tree` (the install made it), or in the
 * caller's worktree untracked at `HEAD` (a generated input `tree` lacks).
 * A path absent from both, a resolution candidate or a snapshot not written
 * yet, reads absent at the commit as here (`false`). Shared by `needsOf`
 * (the calls) and the commit daemon's `needs` port (`commit-start.ts`).
 */
export function notHeld(input: NotHeldInput): (path: RelativePath) => boolean {
  const { atCommit, tree, copied, listed, caller } = input;
  return (path) => {
    if (atCommit.has(path)) return false;
    if (copied?.has(path) === true) return false;
    if (listed?.(path) === true) return false;
    if (existsSync(join(tree, path))) return true;
    return caller !== undefined && !caller.atHead.has(path) && existsSync(join(caller.root, path));
  };
}

/**
 * D4.9 (review wave-7 B6): the first path a file's closure reads that git
 * does not hold at the commit and that is there to read: in the checkout
 * (the install made it), or in the user's worktree untracked at `HEAD` (a
 * generated input the checkout lacks). A path absent from both, a
 * resolution candidate or a snapshot not written yet, reads absent at the
 * commit as here: no reason. `null` when none. Row 023-08: `copied`
 * names the paths a proof side wrote into the checkout on purpose.
 */
export async function needsOf(input: {
  readonly root: AbsolutePath;
  readonly commit: string;
  readonly tree: AbsolutePath;
  readonly copied?: ReadonlySet<RelativePath>;
  /** Row 023-42 (review 0.1.597 B3): each git read ends by this many ms; the default ceiling otherwise. */
  readonly within?: () => number;
  /** Row 023-108: a folder read held when `tree` lists only the names these blobs track. */
  readonly listed?: (blobs: ReadonlyMap<RelativePath, FileHash>) => (path: RelativePath) => boolean;
}): Promise<(file: KeyedFile) => string | null> {
  const { root, tree } = input;
  // Row 023-48 (V1): a path under a tracked symlink is held as the link resolves at each commit.
  const atCommit = await heldAt(root, input.commit, input.within?.());
  const atHead = await heldAt(root, "HEAD", input.within?.());
  const missing = notHeld({
    atCommit,
    tree,
    copied: input.copied,
    listed: input.listed?.(atCommit.blobs),
    caller: { root, atHead },
  });
  return (file) => {
    if (!("key" in file.at)) return null;
    for (const path of file.at.loads ?? []) {
      if (missing(path)) return path;
    }
    return null;
  };
}
