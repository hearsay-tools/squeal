import { createHash } from "node:crypto";
import { lstatSync, readdirSync, realpathSync, type Stats } from "node:fs";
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
 *
 * Row 025-58 (spec 025 D21, redo after reviews 025-w17 and 025-w17-r2): a
 * listing path is read on demand (`listingViews`), since the stat cache holds
 * files only; before that row every list naming one had no view and was
 * walked at each start. The view proves a walk only where it holds what the
 * walk could read, so it fails closed: a symlink anywhere along the path or
 * among its entries, or any read error, gives no view and the list is walked.
 * `VIEW_ENCODING` moved past `/3` (an unreleased candidate's), so no earlier
 * record certifies this view.
 */

/** Bumped when the view's content changes; an earlier record then matches no view. */
const VIEW_ENCODING = "squeal-walk-view/4";

/**
 * The view of `list` for `ref` here; `undefined` when a present file is not
 * hashed yet or a listing path has no view (`listingViews`).
 */
export type WalkView = (ref: TestFileRef, list: readonly RelativePath[]) => string | undefined;

/** Views read from the stat cache and the index's environments, as they stand at each call. */
export function walkViews(context: Pick<SchedulerContext, "root" | "keys">): WalkView {
  const hashOf = gitEntryByKind(context.root, (path) => context.keys.cache.hashOf(path));
  const listing = listingViews(context.root);
  return (ref, list) => {
    const environment = context.keys.index.environment(ref.project);
    const installed = context.keys.installedOf(ref.project);
    if (environment === undefined || installed === undefined) return undefined;
    const view = createHash("sha256").update(`${VIEW_ENCODING}\0${environment}\0${installed}\0`);
    for (const path of list) {
      const directory = listedDirectory(path);
      if (directory !== null) {
        const seen = listing(directory);
        if (seen === undefined) return undefined;
        view.update(`${path}\0${seen}\n`);
        continue;
      }
      let hash = hashOf(path);
      if (hash === undefined) {
        // A present file the cache has not hashed.
        if (isFileSync(join(context.root, path) as AbsolutePath)) return undefined;
        hash = null;
      }
      view.update(`${path}\0${hash ?? "-"}\n`);
    }
    return view.digest("base64");
  };
}

/**
 * Row 025-58: what a walk of the listed `directory` under `root` could read,
 * read at each call, hashed: its own kind and, for a directory, each entry's
 * name with its kind, as one `JSON.stringify` (names as hex of their bytes),
 * so no name can stand for a delimiter (review 025-w17-r2 B3). `undefined`
 * where it could not prove that: a symlink at or above it under `root`
 * (review 025-w17-r2 B2) or among its entries, a path that escapes `root`,
 * a read error. Nothing here names a repository, runner or path.
 */
function listingViews(root: AbsolutePath): (directory: RelativePath) => string | undefined {
  let real: string | undefined;
  return (directory) => {
    const parts = directory === "" ? [] : directory.split("/");
    if (parts.some((part) => part === "" || part === "." || part === "..")) return undefined;
    try {
      real ??= realpathSync(root);
      const own = ownKind(root, parts);
      if (own === undefined) return undefined;
      const seen: unknown[] = [own];
      if (own === "d") {
        const entries = readdirSync(join(root, directory), {
          withFileTypes: true,
          encoding: "buffer",
        });
        // Every component counts, after the read too: the real path is the path itself under the root.
        if (realpathSync(join(root, directory)) !== join(real, directory)) return undefined;
        const named: [string, string][] = [];
        for (const entry of entries) {
          if (entry.isSymbolicLink()) return undefined;
          named.push([entry.name.toString("hex"), kindOf(entry)]);
        }
        seen.push(named.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
      }
      return createHash("sha256").update(JSON.stringify(seen)).digest("base64");
    } catch {
      return undefined;
    }
  };
}

/**
 * The kind of `parts` under `root`, read one component at a time without
 * following a symlink: `d`, `f`, `o`, or `-` where a component is missing or
 * a file stands where a directory would; `undefined` at any symlink.
 */
function ownKind(root: AbsolutePath, parts: readonly string[]): string | undefined {
  let path: string = root;
  for (const [at, part] of parts.entries()) {
    path = join(path, part);
    const stats = lstatSync(path, { throwIfNoEntry: false });
    if (stats === undefined) return "-";
    if (stats.isSymbolicLink()) return undefined;
    if (at < parts.length - 1 && !stats.isDirectory()) return "-";
    if (at === parts.length - 1) return kindOf(stats);
  }
  return "d";
}

/** `f` a file, `d` a directory, `o` anything else that is no symlink. */
function kindOf(entry: Pick<Stats, "isFile" | "isDirectory">): string {
  return entry.isFile() ? "f" : entry.isDirectory() ? "d" : "o";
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
