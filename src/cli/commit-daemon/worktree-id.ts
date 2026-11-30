import { existsSync } from "node:fs";
import { worktreeIdFor, worktreeIdOfRealPath } from "../../core/fs/git-layout.js";
import type { AbsolutePath, WorktreeId } from "../../core/types/common.js";

/** The daemon's worktree id, also once its tree is gone (a commit daemon's exit removes it). */
export function idOf(root: AbsolutePath): WorktreeId {
  return existsSync(root) ? worktreeIdFor(root) : worktreeIdOfRealPath(root);
}
