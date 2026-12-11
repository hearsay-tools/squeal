import { createHash } from "node:crypto";
import { join } from "node:path";
import { sameList } from "../fs/compare.js";
import { isFileSync } from "../keys/files.js";
import { gitEntryByKind, listedDirectory } from "../keys/observed.js";
import { type OwnWalk, writeOwnWalks } from "../store/list-walks.js";
import { connectionOf } from "../store/store.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";

/*
 * Row 025-49 (spec 025 D13): what a walk of a test file reads, as far as its
 * list names it here: the project's environment hash, the project's whole
 * installed-dependency fingerprint and, for each listed path in order, its
 * hash or its absence. Two equal views over one list give the walk the same
 * files, so the walk that returned that list here returns it again
 * (`listTrust`, `test_file_own_walks`).
 *
 * Review 0.1.785 B1: the environment hash alone can stand while installed
 * packages move: a key's dependency segment (`DependencyKeys.of`) and a
 * runner's resolution can read packages the environment leaves out. The
 * whole fingerprint covers every segment the key could take, so any install
 * change moves the view. `VIEW_ENCODING` names this content: a record made
 * by an earlier view holds no fingerprint and never equals one now, so it
 * proves nothing and its list is walked.
 *
 * The key over the list is no stand-in at a start's first lookup: the start
 * asks for proof before it assembles the key. The view needs every present
 * path hashed: a present path the stat cache has not hashed (an untracked
 * file before `trackUntracked`) gives no view, so its list proves nothing
 * this way and is walked as before. A path is read as the key's own file test
 * reads it (`listTrust`): a missing path, or a directory where the list names
 * a file, is absent.
 */

/** Bumped when the view's content changes; an earlier record then matches no view. */
const VIEW_ENCODING = "squeal-walk-view/2";

/** The view of `list` for `ref` here; `undefined` when one present path is not hashed yet. */
export type WalkView = (ref: TestFileRef, list: readonly RelativePath[]) => string | undefined;

/** Views read from the stat cache and the index's environments, as they stand at each call. */
export function walkViews(context: Pick<SchedulerContext, "root" | "keys">): WalkView {
  const hashOf = gitEntryByKind(context.root, (path) => context.keys.cache.hashOf(path));
  return (ref, list) => {
    const environment = context.keys.index.environment(ref.project);
    const installed = context.keys.installedOf(ref.project);
    if (environment === undefined || installed === undefined) return undefined;
    const view = createHash("sha256").update(`${VIEW_ENCODING}\0${environment}\0${installed}\0`);
    for (const path of list) {
      let hash = hashOf(path);
      if (hash === undefined) {
        // A listing path the cache has not listed, or a present file it has not hashed.
        if (listedDirectory(path) !== null) return undefined;
        if (isFileSync(join(context.root, path) as AbsolutePath)) return undefined;
        hash = null;
      }
      view.update(`${path}\0${hash ?? "-"}\n`);
    }
    return view.digest("base64");
  };
}

/** A test file's stored list before a walk, and its view then (`walk-view.ts`). */
export interface StoredView {
  readonly paths: readonly RelativePath[];
  readonly view: string | undefined;
}

/**
 * Row 025-49 (spec 025 D13): of `resolved`, the walks that returned the list
 * stored before them, keyed, with the view unchanged across the walk: what
 * the walk read stands as it was before the runner was asked. The rest drop
 * this worktree's record: a changed list, a file with no key, a path not
 * hashed, a view that moved while the runner walked (a file edit the stat
 * cache took meanwhile, an environment read again).
 */
export function ownWalksOf(
  context: SchedulerContext,
  resolved: readonly TestFileRef[],
  before: ReadonlyMap<TestFileRef, StoredView>,
  views: WalkView,
): OwnWalkWrite {
  const walks: OwnWalk[] = [];
  const dropped: TestFileRef[] = [];
  for (const ref of resolved) {
    const prior = before.get(ref);
    const paths = context.keys.index.closure(ref)?.paths;
    const key = context.keys.index.key(ref);
    const view = prior?.view;
    const same =
      prior !== undefined &&
      paths !== undefined &&
      key !== null &&
      view !== undefined &&
      sameList(prior.paths, paths) &&
      views(ref, paths) === view;
    if (same) walks.push({ testFile: ref, key, view });
    else dropped.push(ref);
  }
  return { walks, dropped };
}

/** Row 025-49: this worktree's records a start walk writes and drops (`writeOwnWalks`). */
export interface OwnWalkWrite {
  readonly walks: readonly OwnWalk[];
  readonly dropped: readonly TestFileRef[];
}

/** Writes `own` inside the caller's transaction; a store `openStore` did not open holds none. */
export function recordOwnWalks(context: SchedulerContext, own: OwnWalkWrite): void {
  let conn: ReturnType<typeof connectionOf>;
  try {
    conn = connectionOf(context.store);
  } catch {
    return;
  }
  writeOwnWalks(conn, context.worktreeId, own.walks, own.dropped, context.now());
}
