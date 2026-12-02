import type { Dirent, Stats } from "node:fs";
import { readdir, realpath } from "node:fs/promises";
import { dirname } from "node:path";
import { mapConcurrent } from "../fs/concurrency.js";
import { isMissing } from "../fs/errors.js";
import { runGit, splitNul } from "../fs/git.js";
import { hasGitEntry } from "../fs/git-layout.js";
import { toAbsolute, toRelative } from "../fs/paths.js";
import type { AbsolutePath, CommitSha, RelativePath } from "../types/common.js";
import type { CandidatePath, FileStat } from "../types/watcher.js";
import { filesUnderLinksChunked, walkFilesChunked } from "./chunked-walk.js";
import type { Exclusions } from "./exclusions.js";
import { checkIgnored, ignoredLinks } from "./git.js";
import { isLinkedDir, SymlinkProbe } from "./links.js";
import { isGitMetadata, selfAndAncestors } from "./paths.js";
import { type LstatSyncFn, NestedRepoMemo, StatChunks } from "./stat-chunks.js";

/** What the assembly needs to know about the worktree at the time of one batch. */
export interface CandidateContext {
  readonly root: AbsolutePath;
  readonly exclusions: Exclusions;
  /** Relative extra files: ignored, but watched because a closure references them. */
  readonly extraFiles: ReadonlySet<RelativePath>;
  /** The caller's tracked paths (the stat cache). Read only when a batch needs it. */
  readonly trackedPaths: () => Iterable<RelativePath>;
  /** Monotonic millisecond clock for stat chunking; defaults to `performance.now`. */
  readonly clock?: () => number;
  /** Synchronous `lstat` override for tests; defaults to `node:fs`'s `lstatSync`. */
  readonly lstatSync?: LstatSyncFn;
  /** Returns true once the caller stopped; checked at chunk yields to end the pass early. */
  readonly stopped?: () => boolean;
}

export interface HintCandidates {
  readonly paths: CandidatePath[];
  /** Directories that appeared and are ignored: the watch spec should exclude them. */
  readonly ignoredDirs: RelativePath[];
  /** Paths of the batch that are symlinks to directories below the root. */
  readonly linkedDirs: RelativePath[];
}

export interface ReconcileCandidates {
  readonly paths: CandidatePath[];
  /** Symlinked directories observed like project directories, with the realpath of each target. */
  readonly linkedDirs: ReadonlyMap<RelativePath, AbsolutePath>;
  /** Every symlinked directory among the candidates, observed or not, with its target's realpath. */
  readonly links: ReadonlyMap<RelativePath, AbsolutePath>;
  /** Regular files with `nlink > 1`, path to inode, recorded from the pass's own `lstat`. */
  readonly hardLinked: ReadonlyMap<RelativePath, number>;
}

/**
 * Turns the paths of one debounced batch into candidates.
 *
 * Paths under `.git`, under an excluded path, or inside a nested repository
 * are dropped. The rest go through one `git check-ignore`. A surviving
 * directory is expanded into the files under it, which go through a second
 * `check-ignore` when there are any; the hint itself said nothing about them.
 * A path that no longer exists is reported with a `null` stat, together with
 * every tracked path under it, so a deleted or renamed-away directory reports
 * the files that went with it.
 */
export async function candidatesFromHints(
  ctx: CandidateContext,
  absPaths: Iterable<AbsolutePath>,
): Promise<HintCandidates> {
  const chunks = chunksFor(ctx);
  if (chunks.stopped) return emptyHints();
  const nested = new NestedRepoMemo(ctx.root, chunks);
  const relList = collectRelativeHints(ctx, absPaths);
  const kept = await filterNestedHints(nested, relList);
  if (kept === null) return emptyHints();

  const ignored = await checkIgnored(
    ctx.root,
    kept.filter((p) => !ctx.extraFiles.has(p)),
  );
  if (chunks.stopped) return emptyHints();

  const state = await classifyKeptHints(ctx, chunks, nested, kept, ignored);
  if (state === null) return emptyHints();

  const walkedIgnored = await checkIgnored(
    ctx.root,
    state.walked.filter((p) => !ctx.extraFiles.has(p)),
  );
  if (chunks.stopped) return emptyHints();
  const walkedKept = state.walked.filter((rel) => !walkedIgnored.has(rel));
  if (!(await statAllInto(chunks, ctx.root, walkedKept, state.out))) return emptyHints();
  // A path under a deleted directory may have reappeared since; re-stat it.
  const nullPaths: RelativePath[] = [];
  for (const [rel, stat] of state.out) {
    if (stat === null) nullPaths.push(rel);
  }
  if (!(await statAllInto(chunks, ctx.root, nullPaths, state.out))) return emptyHints();
  return {
    paths: sortCandidates(state.out),
    ignoredDirs: state.ignoredDirs,
    linkedDirs: state.linkedDirs,
  };
}

function collectRelativeHints(
  ctx: CandidateContext,
  absPaths: Iterable<AbsolutePath>,
): RelativePath[] {
  const relPaths = new Set<RelativePath>();
  for (const abs of absPaths) {
    const rel = toRelative(ctx.root, abs);
    if (rel === null || isGitMetadata(rel) || ctx.exclusions.excludes(abs)) continue;
    relPaths.add(rel);
  }
  return [...relPaths];
}

async function filterNestedHints(
  nested: NestedRepoMemo,
  relList: readonly RelativePath[],
): Promise<RelativePath[] | null> {
  const kept: RelativePath[] = [];
  for (let i = 0; i < relList.length; i++) {
    const rel = relList[i] as RelativePath;
    let inside = nested.tryIsInsideSync(rel);
    if (inside === null) {
      inside = await nested.isInsideAsync(rel);
      if (inside === null) return null;
    }
    if (!inside) kept.push(rel);
  }
  return kept;
}

interface ClassifiedHints {
  readonly out: Map<RelativePath, FileStat | null>;
  readonly ignoredDirs: RelativePath[];
  readonly linkedDirs: RelativePath[];
  readonly walked: RelativePath[];
}

async function classifyKeptHints(
  ctx: CandidateContext,
  chunks: StatChunks,
  nested: NestedRepoMemo,
  kept: readonly RelativePath[],
  ignored: ReadonlySet<RelativePath>,
): Promise<ClassifiedHints | null> {
  const out = new Map<RelativePath, FileStat | null>();
  const ignoredDirs: RelativePath[] = [];
  const linkedDirs: RelativePath[] = [];
  const walked: RelativePath[] = [];
  let tracked: Set<RelativePath> | null = null;
  const trackedSet = () => {
    tracked ??= new Set(ctx.trackedPaths());
    return tracked;
  };

  for (let i = 0; i < kept.length; i++) {
    const rel = kept[i] as RelativePath;
    const abs = toAbsolute(ctx.root, rel);
    if (!chunks.fellBack && chunks.due()) {
      if (!(await chunks.yieldTurn())) return null;
    }
    const stats = chunks.fellBack
      ? await chunks.lstatOrNullAsync(abs)
      : chunks.lstatOrNullSync(abs);
    if (chunks.stopped) return null;
    if (stats?.isDirectory()) {
      if (ignored.has(rel)) ignoredDirs.push(rel);
      else {
        if (trackedSet().has(rel)) out.set(rel, null);
        const files = await walkFilesChunked(ctx, chunks, nested, rel);
        if (files === null) return null;
        walked.push(...files);
      }
    } else {
      if (stats?.isSymbolicLink()) {
        if (await isLinkedDir(abs)) linkedDirs.push(rel);
        if (chunks.stopped) return null;
      }
      if (!ignored.has(rel)) recordHintStat(rel, stats, trackedSet, out);
    }
  }
  return { out, ignoredDirs, linkedDirs, walked };
}

function recordHintStat(
  rel: RelativePath,
  stats: Stats | null,
  trackedSet: () => ReadonlySet<RelativePath>,
  out: Map<RelativePath, FileStat | null>,
): void {
  out.set(rel, stats ? toFileStat(stats) : null);
  if (stats) return;
  for (const path of trackedSet()) {
    if (path.startsWith(`${rel}/`)) out.set(path, null);
  }
}

/**
 * Candidates for a reconciliation pass: what git status reports and the files
 * committed since the last pass (`committedSince`), plus every tracked path
 * and extra file, re-stat'ed, plus every file under a symlinked directory
 * among them that git does not ignore, which git never lists. Only `.git`
 * metadata and paths inside nested repositories are dropped; git status
 * already leaves ignored files out, and the caller's tracked paths are
 * trusted.
 *
 * Spec 001 D2: "`git status --porcelain` plus a re-stat of every file in the
 * hash cache."
 */
export async function candidatesForReconcile(
  ctx: CandidateContext,
  statusPaths: Iterable<RelativePath>,
): Promise<ReconcileCandidates> {
  const chunks = chunksFor(ctx);
  if (chunks.stopped) return emptyReconcile();
  const nested = new NestedRepoMemo(ctx.root, chunks);
  const all = new Set<RelativePath>([...statusPaths, ...ctx.trackedPaths(), ...ctx.extraFiles]);
  const paths = [...all].filter((rel) => !isGitMetadata(rel));
  const symlinks = new Set<RelativePath>();
  const hardLinked = new Map<RelativePath, number>();
  const stats = await statReconcilePaths(ctx, chunks, nested, paths, symlinks, hardLinked);
  if (stats === null) return emptyReconcile();

  const out = new Map<RelativePath, FileStat | null>();
  paths.forEach((rel, idx) => {
    const stat = stats[idx];
    if (stat !== undefined) out.set(rel, stat);
  });
  // Task 001-192: only a symlink can be a linked directory, and the stat above already tells
  // which paths are, so the link probe does not stat every path a second time.
  const linkCandidates = [...out.keys()].filter((rel) => symlinks.has(rel));
  const { links, linkedDirs } = await linksAmong(ctx.root, linkCandidates);
  if (chunks.stopped) return emptyReconcile();
  const linkedFiles = await filesUnderLinksChunked(ctx, chunks, nested, linkedDirs.keys());
  if (linkedFiles === null) return emptyReconcile();
  if (!(await statAllInto(chunks, ctx.root, linkedFiles, out, hardLinked))) return emptyReconcile();
  return { paths: sortCandidates(out), linkedDirs, links, hardLinked };
}

function classifyReconcileStat(
  rel: RelativePath,
  st: Stats | null,
  symlinks: Set<RelativePath>,
  hardLinked: Map<RelativePath, number>,
): FileStat | null {
  if (st?.isSymbolicLink()) symlinks.add(rel);
  else if (st?.isFile() && st.nlink > 1) hardLinked.set(rel, st.ino);
  return st && !st.isDirectory() ? toFileStat(st) : null;
}

async function statReconcilePaths(
  ctx: CandidateContext,
  chunks: StatChunks,
  nested: NestedRepoMemo,
  paths: readonly RelativePath[],
  symlinks: Set<RelativePath>,
  hardLinked: Map<RelativePath, number>,
): Promise<(FileStat | null | undefined)[] | null> {
  const stats = new Array<FileStat | null | undefined>(paths.length);
  let i = 0;
  for (; i < paths.length; i++) {
    if (chunks.due()) {
      if (!(await chunks.yieldTurn())) return null;
    }
    const rel = paths[i] as RelativePath;
    const st = chunks.lstatOrNullSync(toAbsolute(ctx.root, rel));
    // Only a directory can hold a `.git` entry itself; for anything else, probe the ones above it.
    const probe = st?.isDirectory() ? rel : parentDir(rel);
    let inside: boolean | null = probe === null ? false : nested.tryIsInsideSync(probe);
    if (inside === null) {
      inside = await nested.isInsideAsync(probe as RelativePath);
      if (inside === null) return null;
    }
    stats[i] = inside ? undefined : classifyReconcileStat(rel, st, symlinks, hardLinked);
    if (chunks.fellBack) {
      i += 1;
      break;
    }
  }
  if (i < paths.length) {
    if (chunks.stopped) return null;
    const rest = await statReconcileAsync(
      ctx,
      chunks,
      nested,
      paths.slice(i),
      symlinks,
      hardLinked,
    );
    if (rest === null) return null;
    for (let j = 0; j < rest.length; j++) stats[i + j] = rest[j];
  }
  return stats;
}

async function statReconcileAsync(
  ctx: CandidateContext,
  chunks: StatChunks,
  nested: NestedRepoMemo,
  paths: readonly RelativePath[],
  symlinks: Set<RelativePath>,
  hardLinked: Map<RelativePath, number>,
): Promise<(FileStat | null | undefined)[] | null> {
  const stats = await mapConcurrent(paths, async (rel) => {
    if (chunks.stopped) return undefined;
    const st = await chunks.lstatOrNullAsync(toAbsolute(ctx.root, rel));
    const probe = st?.isDirectory() ? rel : parentDir(rel);
    if (probe !== null) {
      const inside = await nested.isInsideAsync(probe);
      if (inside === null || inside) return undefined;
    }
    return classifyReconcileStat(rel, st, symlinks, hardLinked);
  });
  return chunks.stopped ? null : stats;
}

/**
 * Row 011-199: the files a commit may have added since the last pass read
 * `since`, which neither git status nor the stat cache lists when the
 * commit came before the watcher's event. Nothing while `HEAD` stays, or is
 * unborn. With no `since` (the first pass, or one that saw no commit), or one
 * git no longer has (a rewrite, then a prune), every file git tracks.
 */
export async function committedSince(
  root: AbsolutePath,
  since: CommitSha | undefined,
  head: CommitSha,
): Promise<RelativePath[]> {
  if (head === null || since === head) return [];
  if (since != null) {
    const diff = ["diff", "--name-only", "--no-renames", "-z", since, head, "--"];
    const changed = await runGit(root, diff).catch(() => null);
    if (changed !== null) return splitNul(changed);
  }
  return splitNul(await runGit(root, ["ls-files", "-z", "--cached"]));
}

/** The symlinked directories among `paths` (`topLinks`), and those observed (`observedLinks`). */
export async function linksAmong(
  root: AbsolutePath,
  paths: readonly RelativePath[],
): Promise<Pick<ReconcileCandidates, "links" | "linkedDirs">> {
  const links = await topLinks(root, paths);
  return { links, linkedDirs: await observedLinks(root, links) };
}

/** The files a reconciliation pass walks under the observed `linkedDirs`. */
export async function filesUnderLinks(
  ctx: CandidateContext,
  linkedDirs: Iterable<RelativePath>,
  nested = new NestedRepoProbe(ctx.root),
): Promise<RelativePath[]> {
  const files: RelativePath[] = [];
  for (const link of linkedDirs) files.push(...(await walkFiles(ctx, nested, link)));
  return files;
}

/** The symlinked directories among `paths` below the root and beyond no other link, with each target's realpath. */
async function topLinks(
  root: AbsolutePath,
  paths: readonly RelativePath[],
): Promise<Map<RelativePath, AbsolutePath>> {
  const probe = new SymlinkProbe(root);
  const links = new Map<RelativePath, AbsolutePath>();
  const linked = await mapConcurrent(paths, (rel) => isLinkedDir(toAbsolute(root, rel)));
  for (const [i, rel] of paths.entries()) {
    const abs = toAbsolute(root, rel);
    if (!linked[i] || (await probe.linkAbove(rel)) !== null) continue;
    const target = await realpath(abs).catch(() => null);
    if (target !== null) links.set(rel, target);
  }
  return links;
}

/**
 * The links among `links` observed like project directories: git ignores
 * neither the link nor a directory at its path, the target is not in another
 * repository, and the target is neither the root nor a directory above it.
 * Links inside a target are not followed, so no walk loops.
 */
async function observedLinks(
  root: AbsolutePath,
  links: ReadonlyMap<RelativePath, AbsolutePath>,
): Promise<Map<RelativePath, AbsolutePath>> {
  const observed = new Map<RelativePath, AbsolutePath>();
  for (const [rel, target] of links) {
    if (holdsRoot(root, target)) continue;
    if (!(await inOtherRepository(root, target))) observed.set(rel, target);
  }
  for (const link of await ignoredLinks(root, [...observed.keys()])) observed.delete(link);
  return observed;
}

/**
 * True when `target`, or a directory above it that does not also hold the
 * root, has a `.git` entry: the target belongs to a repository other than
 * the root's, at that repository's root or below it, whether that repository
 * is nested in this worktree or outside it. A repository enclosing both the
 * root and the target is not another one, so an ordinary directory beside a
 * worktree that lives inside a checkout is still observed.
 */
export async function inOtherRepository(
  root: AbsolutePath,
  target: AbsolutePath,
): Promise<boolean> {
  for (let dir = target; !holdsRoot(root, dir); dir = dirname(dir)) {
    if (await hasGitEntry(dir)) return true;
  }
  return false;
}

/** True when `dir` is the root or a directory above it. */
export function holdsRoot(root: AbsolutePath, dir: AbsolutePath): boolean {
  return root === dir || root.startsWith(dir.endsWith("/") ? dir : `${dir}/`);
}

/** Caches "does this directory hold a `.git` entry" for one batch. */
class NestedRepoProbe {
  private readonly cache = new Map<RelativePath, Promise<boolean>>();

  constructor(private readonly root: AbsolutePath) {}

  /** True when `rel`, or a directory above it below the root, holds a `.git` entry. */
  async isInside(rel: RelativePath): Promise<boolean> {
    for (const dir of selfAndAncestors(rel)) {
      let hit = this.cache.get(dir);
      if (!hit) {
        hit = hasGitEntry(toAbsolute(this.root, dir));
        this.cache.set(dir, hit);
      }
      if (await hit) return true;
    }
    return false;
  }
}

/** Files and symlinks under `dir`, skipping `.git`, excluded paths and nested repositories. */
async function walkFiles(
  ctx: CandidateContext,
  nested: NestedRepoProbe,
  dir: RelativePath,
): Promise<RelativePath[]> {
  const files: RelativePath[] = [];
  const pending = [dir];
  for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
    let entries: Dirent[];
    try {
      entries = await readdir(toAbsolute(ctx.root, next), { withFileTypes: true });
    } catch (error) {
      if (isMissing(error)) continue;
      throw error;
    }
    for (const entry of entries) {
      if (entry.name === ".git") continue;
      const rel = `${next}/${entry.name}`;
      if (ctx.exclusions.excludes(toAbsolute(ctx.root, rel))) continue;
      if (entry.isDirectory()) {
        if (!(await nested.isInside(rel))) pending.push(rel);
      } else {
        files.push(rel);
      }
    }
  }
  return files;
}

function chunksFor(ctx: CandidateContext): StatChunks {
  return new StatChunks({
    ...(ctx.clock === undefined ? {} : { clock: ctx.clock }),
    ...(ctx.lstatSync === undefined ? {} : { lstatSync: ctx.lstatSync }),
    ...(ctx.stopped === undefined ? {} : { stopped: ctx.stopped }),
  });
}

/** Stats `rels` through `chunks` and writes each file/symlink stat (or `null`) into `out`. */
async function statAllInto(
  chunks: StatChunks,
  root: AbsolutePath,
  rels: readonly RelativePath[],
  out: Map<RelativePath, FileStat | null>,
  hardLinked?: Map<RelativePath, number>,
): Promise<boolean> {
  if (rels.length === 0) return !chunks.stopped;
  const stats = await chunks.statMany(rels.map((rel) => toAbsolute(root, rel)));
  if (stats === null) return false;
  for (let i = 0; i < rels.length; i++) {
    const rel = rels[i] as RelativePath;
    const st = stats[i] ?? null;
    out.set(rel, st && !st.isDirectory() ? toFileStat(st) : null);
    if (hardLinked !== undefined) {
      if (st?.isFile() && st.nlink > 1) hardLinked.set(rel, st.ino);
      else hardLinked.delete(rel);
    }
  }
  return true;
}

function emptyHints(): HintCandidates {
  return { paths: [], ignoredDirs: [], linkedDirs: [] };
}

function emptyReconcile(): ReconcileCandidates {
  return { paths: [], linkedDirs: new Map(), links: new Map(), hardLinked: new Map() };
}

function parentDir(rel: RelativePath): RelativePath | null {
  const slash = rel.lastIndexOf("/");
  return slash < 0 ? null : rel.slice(0, slash);
}

function toFileStat(stats: Stats): FileStat {
  return { mtimeMs: stats.mtimeMs, ctimeMs: stats.ctimeMs, size: stats.size, inode: stats.ino };
}

function sortCandidates(map: Map<RelativePath, FileStat | null>): CandidatePath[] {
  return [...map.keys()].sort().map((path) => ({ path, stat: map.get(path) ?? null }));
}
