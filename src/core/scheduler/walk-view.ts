import { createHash } from "node:crypto";
import { join } from "node:path";
import { sameList } from "../fs/compare.js";
import { isFileSync } from "../keys/files.js";
import { gitEntryByKind, listedDirectory } from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import { type OwnWalk, writeOwnWalks } from "../store/list-walks.js";
import { connectionOf } from "../store/store.js";
import type { AbsolutePath, ProjectName, RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";
import { listingViews } from "./listing-view.js";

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
 *
 * Row 025-58 (spec 025 D21, redo after reviews 025-w17 and 025-w17-r2): a
 * listing path is read on demand (`listingViews`, `listing-view.ts`), since
 * the stat cache holds files only; before that row every list naming one had
 * no view and was walked at each start. The view proves a walk only where it
 * holds what the walk could read, so it fails closed: a symlink anywhere
 * along the path or among its entries, or any read error, gives no view and
 * the list is walked.
 *
 * Second repair (review 025-w18 B1): a listing is read live, so a view taken
 * only after a walk can name a state the walk never read. One rule now
 * certifies every record a walk publishes (`unchangedView`): the view taken
 * before the walk (`walkBefore`) must equal the view after it, for the list
 * the walk returned. `VIEW_ENCODING` moved to `/5`, past the candidate's
 * `/4`, whose package records were stamped with the after view alone.
 */

/** Bumped when the view's content changes; an earlier record then matches no view. */
const VIEW_ENCODING = "squeal-walk-view/5";

/**
 * The view of `list` for `ref` here; `undefined` when a present file is not
 * hashed yet or a listing path has no view (`listingViews`).
 */
export type WalkView = (ref: TestFileRef, list: readonly RelativePath[]) => string | undefined;

/** What a view reads; `undefined` from any of them gives no view. */
interface ViewReads {
  environment(project: ProjectName): string | undefined;
  installed(project: ProjectName): string | undefined;
  /** A listed file's hash, `null` where it is absent as the key reads it. */
  file(path: RelativePath): string | null | undefined;
  listing(directory: RelativePath): string | undefined;
}

/** The view of `list` for `ref` over `reads`: one encoding, whatever the reads. */
function viewOf(reads: ViewReads, ref: TestFileRef, list: readonly RelativePath[]) {
  const environment = reads.environment(ref.project);
  const installed = reads.installed(ref.project);
  if (environment === undefined || installed === undefined) return undefined;
  const view = createHash("sha256").update(`${VIEW_ENCODING}\0${environment}\0${installed}\0`);
  for (const path of list) {
    const directory = listedDirectory(path);
    const seen = directory === null ? reads.file(path) : reads.listing(directory);
    if (seen === undefined) return undefined;
    view.update(`${path}\0${seen ?? "-"}\n`);
  }
  return view.digest("base64");
}

/** The reads as they stand at each call: the stat cache, the index's environments, the disk. */
function liveReads(context: Pick<SchedulerContext, "root" | "keys">): ViewReads {
  const hashOf = gitEntryByKind(context.root, (path) => context.keys.cache.hashOf(path));
  return {
    environment: (project) => context.keys.index.environment(project),
    installed: (project) => context.keys.installedOf(project),
    file: (path) => {
      const hash = hashOf(path);
      if (hash !== undefined) return hash;
      // A present file the cache has not hashed has no view; an absent one reads absent.
      return isFileSync(join(context.root, path) as AbsolutePath) ? undefined : null;
    },
    listing: listingViews(context.root),
  };
}

/** Views read from the stat cache and the index's environments, as they stand at each call. */
export function walkViews(context: Pick<SchedulerContext, "root" | "keys">): WalkView {
  const reads = liveReads(context);
  return (ref, list) => viewOf(reads, ref, list);
}

/**
 * Row 025-58, second repair (review 025-w18 B1): a walk's "before", taken
 * before the runner is asked: the views as they stood then, and the list
 * the store held for each file then (row 025-49's own walk).
 */
export interface WalkBefore {
  readonly views: WalkView;
  /** The stored list of each walked file, by `testFileId`; absent where the store held none. */
  readonly stored: ReadonlyMap<string, readonly RelativePath[]>;
}

/**
 * The before of a walk of `refs`, read now: each project's environment and
 * install, every hash the stat cache holds, and, for each file's stored
 * list, each listed path as the view reads it (a listing, an absence, a file
 * not hashed). A path read no way here (a listing or a file outside the
 * stored list and the cache) has no before, so a list naming it gives no
 * before view: a disk read taken only after the walk certifies nothing.
 */
export function walkBefore(
  context: Pick<SchedulerContext, "root" | "keys" | "store">,
  refs: readonly TestFileRef[],
): WalkBefore {
  const live = liveReads(context);
  const stored = new Map<string, readonly RelativePath[]>();
  const environments = new Map<ProjectName, string | undefined>();
  const installs = new Map<ProjectName, string | undefined>();
  const files = new Map<RelativePath, string | null | undefined>();
  const listings = new Map<RelativePath, string | undefined>();
  if (refs.length === 0) return { views: () => undefined, stored };
  for (const path of context.keys.cache.paths()) files.set(path, live.file(path));
  for (const ref of refs) {
    environments.set(ref.project, live.environment(ref.project));
    installs.set(ref.project, live.installed(ref.project));
    const list = context.store.testFiles.get(ref)?.closure.paths;
    if (list === undefined) continue;
    stored.set(testFileId(ref), list);
    for (const path of list) {
      const directory = listedDirectory(path);
      if (directory !== null) listings.set(directory, live.listing(directory));
      else files.set(path, live.file(path));
    }
  }
  const reads: ViewReads = {
    environment: (project) => environments.get(project),
    installed: (project) => installs.get(project),
    file: (path) => files.get(path),
    listing: (directory) => listings.get(directory),
  };
  return { views: (ref, list) => viewOf(reads, ref, list), stored };
}

/**
 * Row 025-58, second repair: the one rule for every record a walk publishes
 * (spec 025 D13, D22). The view that certifies what a walk of `ref`
 * returned, `list`, is the view before the walk, and only where the view of
 * `list` now equals it: what the walk read stood as it was before the
 * runner was asked. `undefined` (no record, the list walked again) where
 * either has no view or they differ. Own-walk records (`ownWalksOf`) and
 * package views (`storeClosures`) both read it.
 */
export function unchangedView(
  before: WalkBefore,
  after: WalkView,
  ref: TestFileRef,
  list: readonly RelativePath[],
): string | undefined {
  const view = before.views(ref, list);
  return view !== undefined && after(ref, list) === view ? view : undefined;
}

/**
 * Row 025-49 (spec 025 D13): of `resolved`, the walks that returned the list
 * stored before them, keyed, with the view unchanged across the walk
 * (`unchangedView`). The rest drop this worktree's record: a changed list, a
 * file with no key, a path not hashed, a view that moved while the runner
 * walked (a file edit the stat cache took meanwhile, an environment read
 * again, a listing that changed).
 */
export function ownWalksOf(
  context: Pick<SchedulerContext, "keys">,
  resolved: readonly TestFileRef[],
  before: WalkBefore,
  after: WalkView,
): OwnWalkWrite {
  const walks: OwnWalk[] = [];
  const dropped: TestFileRef[] = [];
  for (const ref of resolved) {
    const prior = before.stored.get(testFileId(ref));
    const paths = context.keys.index.closure(ref)?.paths;
    const key = context.keys.index.key(ref);
    const view =
      prior !== undefined && paths !== undefined && key !== null && sameList(prior, paths)
        ? unchangedView(before, after, ref, paths)
        : undefined;
    if (key !== null && view !== undefined) walks.push({ testFile: ref, key, view });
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
