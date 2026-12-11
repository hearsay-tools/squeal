import { createHash } from "node:crypto";
import { type Dirent, lstatSync, readdirSync, realpathSync, type Stats, statSync } from "node:fs";
import { isAbsolute, join, relative, sep } from "node:path";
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
 * Row 025-58 (spec 025 D21): a listing path is read on demand, since the
 * stat cache holds files only: before that row every list naming a listing
 * path had no view and was walked at each start.
 *
 * Review 025-w17 B2: a walk reads a directory's entries by kind as well as
 * by name (a walk selecting files skips a directory named `item.ts`), so a
 * view of names alone let an empty directory replaced by a file of its name
 * keep an old walk proven. The view of a listing path now holds what a walk
 * of it could read (`listingViews`): the directory's own kind, then each
 * entry's name with its kind, a symlink by what it resolves to. Any change a
 * walk could see moves the view; a kind it cannot read gives no view, so the
 * list is walked. It is not the key's listing hash (`Listings.hashOf`, names
 * only): the view only proves a walk, and may move where the key does not.
 */

/** Bumped when the view's content changes; an earlier record then matches no view. */
const VIEW_ENCODING = "squeal-walk-view/3";

/** The view of `list` for `ref` here; `undefined` when one present file is not hashed yet. */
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
        const hash = listing(directory);
        if (hash === undefined) return undefined;
        view.update(`${path}\0${hash}\n`);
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

/** Errors that read a path as absent: missing, under a file, or a symlink loop. */
const ABSENT = new Set(["ENOENT", "ENOTDIR", "ELOOP"]);

function absent(error: unknown): boolean {
  return ABSENT.has((error as NodeJS.ErrnoException).code ?? "");
}

/**
 * Review 025-w17 B2: the view of a listed directory under `root`, read when
 * asked: its own kind, then its entries sorted by name, each with its kind.
 * `-` when it is absent or not a directory's path; `undefined` when a kind
 * or the listing cannot be read (a permission, say).
 */
function listingViews(root: AbsolutePath): (directory: RelativePath) => string | undefined {
  let kinds: EntryKinds | undefined;
  return (directory) => {
    try {
      kinds ??= { root: realpathSync(root) };
    } catch {
      return undefined;
    }
    const at = join(root, directory);
    // The worktree root is a directory by what it is; its own path is no input.
    const own = directory === "" ? "d" : pathKind(at, kinds);
    if (own === undefined) return undefined;
    if (own !== "d" && !own.startsWith("ld\0")) return `${own}\n`;
    let entries: Dirent[];
    try {
      entries = readdirSync(at, { withFileTypes: true });
    } catch (error) {
      return absent(error) ? "-\n" : undefined;
    }
    const lines = [`${own}\n`];
    for (const entry of entries.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))) {
      const kind = kindOf(entry, join(at, entry.name), kinds);
      if (kind === undefined) return undefined;
      lines.push(`${entry.name}\0${kind}\n`);
    }
    return createHash("sha256").update(lines.join("")).digest("base64");
  };
}

interface EntryKinds {
  /** The worktree root, symlinks resolved: a target inside it is named relative to it. */
  readonly root: string;
}

/** The kind of the entry at `path`, not following a symlink at it; `-` when absent. */
function pathKind(path: string, kinds: EntryKinds): string | undefined {
  try {
    return kindOf(lstatSync(path), path, kinds);
  } catch (error) {
    return absent(error) ? "-" : undefined;
  }
}

/**
 * `f` a file, `d` a directory, `p`, `s`, `c`, `b` the others; a symlink is
 * `l` with what it resolves to: the target's kind and path (inside the
 * worktree relative to it, so equal worktrees read alike), `l-` when it
 * resolves to nothing. `undefined` when the kind cannot be read.
 */
function kindOf(entry: Dirent | Stats, path: string, kinds: EntryKinds): string | undefined {
  if (entry.isFile()) return "f";
  if (entry.isDirectory()) return "d";
  if (entry.isFIFO()) return "p";
  if (entry.isSocket()) return "s";
  if (entry.isCharacterDevice()) return "c";
  if (entry.isBlockDevice()) return "b";
  if (!entry.isSymbolicLink()) return undefined;
  let target: string;
  let stats: Stats;
  try {
    target = realpathSync(path);
    stats = statSync(target);
  } catch (error) {
    return absent(error) ? "l-" : undefined;
  }
  const kind = kindOf(stats, target, kinds);
  if (kind === undefined) return undefined;
  const inside = relative(kinds.root, target);
  const where =
    inside === ".." || inside.startsWith(`..${sep}`) || isAbsolute(inside) ? target : inside;
  return `l${kind}\0${where}`;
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
