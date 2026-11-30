import { BootstrapAborted } from "./abort.js";
import {
  createGitBundle,
  fullBundleKey,
  SINGLE_THREAD_PACK,
  sharedFullBundle,
} from "./bundle-cache.js";
import { INDEX_HASH, INDEX_SCRIPT, stagedIndex } from "./git-index.js";
import { gitKeeper, gitPlace } from "./git-keeper.js";
import {
  ensureGitTree,
  gitStateOf,
  localGitState,
  remoteGitState,
  sendGit,
  sendIndex,
} from "./git-tree.js";
import { ensureNode, NODE_SCRIPT, scriptCommand } from "./node.js";
import { waitForSsh } from "./ssh-ready.js";
import { BOOTSTRAP_DEADLINES, pause } from "./timing.js";
import { MISSING_EXIT, missingTool } from "./tools.js";
import { unusable } from "./unusable.js";

/*
 * Spec 029 D2: the SSH bootstrap every provider that makes its own machines
 * shares: Node at the local version, the worktree's `.git` there, an
 * SSH-ready wait, and the errors and deadlines around them. Bindings, not
 * `export ... from`, as Biome's `noBarrelFile` asks.
 */
export type { StagedIndex } from "./git-index.js";
export type { GitKeeper, GitPlace } from "./git-keeper.js";
export type { GitState, GitTree } from "./git-tree.js";
export type { SshReadyOptions } from "./ssh-ready.js";
export type { BootstrapDeadlines } from "./timing.js";
export {
  BOOTSTRAP_DEADLINES,
  BootstrapAborted,
  createGitBundle,
  ensureGitTree,
  ensureNode,
  fullBundleKey,
  gitKeeper,
  gitPlace,
  gitStateOf,
  INDEX_HASH,
  INDEX_SCRIPT,
  localGitState,
  MISSING_EXIT,
  missingTool,
  NODE_SCRIPT,
  pause,
  remoteGitState,
  SINGLE_THREAD_PACK,
  scriptCommand,
  sendGit,
  sendIndex,
  sharedFullBundle,
  stagedIndex,
  unusable,
  waitForSsh,
};
