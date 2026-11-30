import { ensureGitTree, gitStateOf, localGitState } from "../bootstrap/git-tree.js";
import { ensureNode } from "../bootstrap/node.js";
import { BOOTSTRAP_DEADLINES } from "../bootstrap/timing.js";

/*
 * Spec 029 D2: moved to the shared SSH bootstrap (`../bootstrap/`); kept
 * for Agent37's callers. Bindings, not `export ... from`, as Biome's
 * `noBarrelFile` asks.
 */
export type { GitState, GitTree } from "../bootstrap/git-tree.js";
export type { BootstrapDeadlines } from "../bootstrap/timing.js";
export { BOOTSTRAP_DEADLINES, ensureGitTree, ensureNode, gitStateOf, localGitState };
