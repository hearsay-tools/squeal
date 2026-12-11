/*
 * Row 015-110: a barrel kept on purpose; biome.json turns noBarrelFile off
 * for it. The key alarm's global entries re-export it as the `keys`
 * namespace, and the alarm compares that emitted code with old releases.
 * The alarm's harness (`test/keys/validity/harness.ts`, `harness/assemble.ts`)
 * finds names through it at releases where their modules differ. Every other
 * file imports the module that defines the name.
 */
export { checkKey } from "./check-key.js";
export {
  assembleClosure,
  CLOSURE_METHOD,
  createDeclaredInputs,
  type DeclaredInputs,
  declaredInputMatcher,
  isInputList,
  normalizeRelativePath,
  sameInputs,
  selectDeclaredInputs,
  type UnmatchedInputs,
  unmatchedInputs,
} from "./closure.js";
export { type DependencyKeys, dependencyKeys } from "./dependencies.js";
export {
  type CoreEnvironmentOptions,
  coreEnvironmentInputs,
  findInstalledLockfile,
  type InstalledDependencies,
  type InstalledLockfile,
  installedDependencies,
  installedDependenciesFingerprint,
  isInstalledLockfile,
} from "./environment.js";
export { environmentHash } from "./environment-hash.js";
export { compileInputGlob, createInputMatcher, globToRegExp } from "./glob.js";
export { KEY_FORMAT_VERSION, KEY_FORMATS_READ_AS_ONE } from "./key-format.js";
export {
  type ClosureUpdate,
  type KeyChange,
  KeyIndex,
  type KeysReadAsOne,
  type ReadAsOne,
} from "./key-index.js";
export { observedModulesMetaKey } from "./modules.js";
export {
  ancestorListings,
  GIT_ENTRY,
  gitEntryByKind,
  Listings,
  listedDirectory,
  listingPath,
  ObservedSets,
  observedDirectMetaKey,
  observedMetaKey,
} from "./observed.js";
export { PackageScans } from "./package-scans.js";
export { InstalledGraph, OPAQUE_BUILTINS, type PackageGraph } from "./packages.js";
export { PnpmGraph } from "./pnpm-graph.js";
export { closuresToReresolve } from "./resolution.js";
export { directoryOf, ReverseIndex, testFileId } from "./reverse-index.js";
export { observedStartupMetaKey, StartupSets } from "./startup.js";
