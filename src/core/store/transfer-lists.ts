import { assembleClosure, createDeclaredInputs, isClosurePath } from "../keys/closure.js";
import { observedModulesMetaKey } from "../keys/modules.js";
import {
  gitEntryHash,
  isObservedToolArtifact,
  observedDirectMetaKey,
  observedMetaKey,
  readSharedEntries,
} from "../keys/observed.js";
import type { AbsolutePath, ProjectName, RelativePath, WorktreeId } from "../types/common.js";
import type { FileHash, TestFileRef } from "../types/keys.js";
import type { PolicyInputs } from "../types/policy.js";
import type { Store } from "../types/store.js";
import type { Rekeying } from "./transfer-rekey.js";

/*
 * Spec 018 D11 as amended 2026-12-05 (row 018-79): the list a worktree's
 * re-key compares, never one another worktree stored: its daemon's, or for
 * `squeal import` with no daemon of this worktree, the stored list with
 * this worktree's declared inputs at the export's commit and the shared
 * observed entries.
 */

const MAP_KEY = {
  observed: observedMetaKey,
  observedDirect: observedDirectMetaKey,
  observedModules: observedModulesMetaKey,
} as const;

/** The store's shared observed entries of a map and project, each read once. */
export function sharedEntries(
  store: Store,
): (map: keyof typeof MAP_KEY, project: ProjectName) => Record<string, RelativePath[]> {
  const entries = new Map<string, Record<string, RelativePath[]>>();
  return (map, project) => {
    const key = MAP_KEY[map](project);
    const read = entries.get(key) ?? readSharedEntries(store, key);
    entries.set(key, read);
    return read;
  };
}

/**
 * Row 018-79: this worktree's re-key over the export commit's `blobs`, by
 * `closure`, its daemon's lists, with the store's shared observed entries
 * as they stand at the re-key (`withObserved`); without one, by
 * `storedClosure` with the files `inputs` selects among the commit's.
 */
export function rekeyingHere(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  blobs: ReadonlyMap<RelativePath, FileHash> | null,
  inputs: PolicyInputs,
  closure?: Rekeying["closure"],
): Rekeying {
  const gitEntry = gitEntryHash(root);
  if (closure !== undefined)
    return { worktreeId, blobs, gitEntry, closure: withObserved(store, closure) };
  const declared = createDeclaredInputs(inputs, blobs?.keys() ?? []);
  return {
    worktreeId,
    blobs,
    gitEntry,
    closure: storedClosure(store, (path) => declared.for(path)),
  };
}

/**
 * A daemon's lists with the store's shared observed entries of each file.
 * The entries are shared by design: an import, this one or another
 * worktree's, adds them before the daemon reads them, which it does at the
 * import's retry (`ImportsSeen`); its list then holds them. Re-keyed over
 * the list before that read, a file would miss its key and run.
 */
function withObserved(
  store: Store,
  closure: Rekeying["closure"],
): (ref: TestFileRef) => readonly RelativePath[] | undefined {
  const entries = sharedEntries(store);
  return (ref) => {
    const own = closure(ref);
    if (own === undefined) return undefined;
    const observed = entries("observed", ref.project)[ref.path] ?? [];
    return assembleClosure({ testFile: ref, paths: own }, [], closurePaths(observed)).paths;
  };
}

/** The observed paths a closure takes: no listing or tool artifact. */
function closurePaths(observed: readonly RelativePath[]): RelativePath[] {
  return observed.filter((p) => isClosurePath(p) && !isObservedToolArtifact(p));
}

/**
 * Row 018-79, for `squeal import` with no daemon of this worktree: the list
 * a daemon starting now keys `ref` by, as its start assembles it
 * (`setClosure` over the stored list): the stored list, `declared`'s inputs
 * of the file (this worktree's `inputs` over the export commit's files) and
 * the shared observed entries. `undefined` without a stored list.
 */
export function storedClosure(
  store: Store,
  declared: (path: RelativePath) => readonly RelativePath[],
): (ref: TestFileRef) => readonly RelativePath[] | undefined {
  const entries = sharedEntries(store);
  return (ref) => {
    const stored = store.testFiles.get(ref)?.closure.paths;
    if (stored === undefined) return undefined;
    const observed = entries("observed", ref.project)[ref.path] ?? [];
    return assembleClosure(
      { testFile: ref, paths: stored.filter((p) => !isObservedToolArtifact(p)) },
      declared(ref.path),
      closurePaths(observed),
    ).paths;
  };
}
