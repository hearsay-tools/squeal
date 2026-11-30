import { INDEX_HASH, INDEX_SCRIPT, stagedIndex } from "../bootstrap/git-index.js";

/*
 * Spec 029 D2: moved to the shared SSH bootstrap (`../bootstrap/`); kept
 * for Agent37's callers. Bindings, not `export ... from`, as Biome's
 * `noBarrelFile` asks.
 */
export type { StagedIndex } from "../bootstrap/git-index.js";
export { INDEX_HASH, INDEX_SCRIPT, stagedIndex };
