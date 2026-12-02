import {
  type Dirent,
  lstatSync as nodeLstatSync,
  readdirSync as nodeReaddirSync,
  watch as nodeWatch,
  type Stats,
} from "node:fs";
import { basename, dirname, join } from "node:path";
import { isMissing } from "../fs/errors.js";
import type { AbsolutePath } from "../types/common.js";
import {
  markFileWatchError,
  type WatcherBackend,
  type WatchHint,
  type WatchListener,
  type WatchOptions,
  type WatchSpec,
  type WatchSubscription,
} from "../types/watcher.js";
import { STAT_CHUNK_MS, StatChunks } from "./stat-chunks.js";
import { Filter, isGitPath } from "./watch-filter.js";

/** Minimal handle returned by `fs.watch`, allowing tests to inject fake watchers. */
export interface DirWatchHandle {
  close(): void;
  on(event: "error", listener: (error: Error) => void): unknown;
}

export type DirWatchFn = (
  dir: AbsolutePath,
  options: { persistent: boolean },
  listener: (event: string, name: string | null) => void,
) => DirWatchHandle;

export type DirLstatSyncFn = (path: AbsolutePath) => Stats | undefined;

export type DirReaddirSyncFn = (
  path: AbsolutePath,
  options: { withFileTypes: true },
) => readonly Dirent[];

export interface DirBackendDeps {
  readonly watch?: DirWatchFn;
  readonly lstatSync?: DirLstatSyncFn;
  readonly readdirSync?: DirReaddirSyncFn;
  readonly clock?: () => number;
}

interface ResolvedDeps {
  readonly watch: DirWatchFn;
  readonly lstatOrNull: (path: AbsolutePath) => Stats | undefined;
  readonly readdirSync: DirReaddirSyncFn;
  readonly clock: () => number;
}

interface WatchedDir {
  readonly w: DirWatchHandle;
  readonly ino: number | undefined;
}

interface WatchedFile {
  readonly w: DirWatchHandle;
  readonly ino: number;
}

interface QueuedDir {
  initial: boolean;
  ino: number | undefined;
}

interface ActiveListing {
  readonly dir: AbsolutePath;
  readonly initial: boolean;
  readonly list: readonly Dirent[];
  index: number;
}

function isLimitError(error: unknown): boolean {
  const code = (error as NodeJS.ErrnoException | null)?.code;
  return code === "ENOSPC" || code === "EMFILE";
}

function toError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}

function childPrefix(path: AbsolutePath): string {
  return path.endsWith("/") ? path : `${path}/`;
}

function resolveDeps(deps: DirBackendDeps = {}): ResolvedDeps {
  const customLstat = deps.lstatSync;
  return {
    watch: deps.watch ?? ((dir, options, listener) => nodeWatch(dir, options, listener)),
    lstatOrNull(path: AbsolutePath): Stats | undefined {
      try {
        return customLstat
          ? (customLstat(path) ?? undefined)
          : nodeLstatSync(path, { throwIfNoEntry: false });
      } catch (error) {
        if (isMissing(error)) return undefined;
        throw error;
      }
    },
    readdirSync: deps.readdirSync ?? ((dir, options) => nodeReaddirSync(dir, options)),
    clock: deps.clock ?? (() => performance.now()),
  };
}

/**
 * Directory-only filesystem watcher tree.
 *
 * One `fs.watch` per directory, none per file: inotify reports a directory's entries by name,
 * so regular files and symlinks need no watch of their own. Symbolic links are listed as
 * entries and never followed (`LinkedWatches` watches link targets).
 *
 * Every directory scan (start, event-discovered directories, nameless rescans, and newly
 * un-excluded paths) runs through one FIFO queue drained in chunks bounded by `STAT_CHUNK_MS`
 * (`src/core/watcher/stat-chunks.ts`: 10 ms keeps an order of magnitude of headroom under the
 * 100 ms hook liveness probe `SOCKET_TIMEOUT_MS` in `src/harness/shared/ensure.ts`), yielding
 * via `StatChunks` on `setImmediate` so the daemon stays responsive during large scans.
 */
class DirTree {
  private closed = false;
  private readonly entries = new Set<AbsolutePath>();
  private readonly watchers = new Map<AbsolutePath, WatchedDir>();
  private readonly fileWatchers = new Map<AbsolutePath, WatchedFile>();
  /**
   * File watches that failed with an error other than the watch limit, by the inode the pass read.
   * Each error makes the feed note it and run a pass, so a retry at every pass would loop; the
   * file is tried again only once the pass reads another inode or leaves it out. A refused watch
   * (ENOSPC, EMFILE) is not recorded: the feed notes the limit once and its retry costs nothing.
   */
  private readonly failedFiles = new Map<AbsolutePath, number>();
  private readonly refused = new Set<AbsolutePath>();
  private readonly queue = new Map<AbsolutePath, QueuedDir>();
  private activeListing: ActiveListing | null = null;
  private drainPromise: Promise<void> | null = null;

  constructor(
    private readonly root: AbsolutePath,
    private readonly filter: Filter,
    private readonly listener: WatchListener,
    private readonly deps: ResolvedDeps,
  ) {}

  /** Queues the root and drains until the start queue is empty or closed. */
  async start(): Promise<void> {
    if (this.closed) return;
    this.enqueue(this.root, true, undefined);
    await this.drain();
  }

  /** Closes every open watch, drops pending scans, and silences further callbacks. */
  close(): void {
    this.closed = true;
    for (const { w } of this.watchers.values()) w.close();
    this.watchers.clear();
    for (const { w } of this.fileWatchers.values()) w.close();
    this.fileWatchers.clear();
    this.failedFiles.clear();
    this.entries.clear();
    this.refused.clear();
    this.queue.clear();
    this.activeListing = null;
  }

  hasWatch(dir: AbsolutePath): boolean {
    return this.watchers.has(dir) || this.refused.has(dir);
  }

  /**
   * Synchronises per-file watches for hard-linked regular files reported by a reconciliation pass.
   * Each new watch is armed before its verifying `lstat`, and kept only if the path is still a
   * regular file with the pass's inode and `nlink > 1`. Refused watches are reported to `onError`
   * without being recorded so the next pass tries them again.
   */
  watchFiles(files: ReadonlyMap<AbsolutePath, number>): void {
    if (this.closed) return;
    for (const file of [...this.fileWatchers.keys()]) {
      if (!files.has(file)) this.closeFileWatch(file);
    }
    for (const [file, ino] of [...this.failedFiles]) {
      if (files.get(file) !== ino) this.failedFiles.delete(file);
    }
    for (const [file, expectedIno] of files) {
      if (this.closed) return;
      if (this.failedFiles.has(file)) continue;
      if (this.ignored(file)) {
        this.closeFileWatch(file);
        continue;
      }
      const have = this.fileWatchers.get(file);
      if (have !== undefined) {
        if (have.ino === expectedIno) continue;
        this.closeFileWatch(file);
      }
      this.armFileWatch(file, expectedIno);
    }
  }

  dropIgnoredFiles(): void {
    for (const file of [...this.fileWatchers.keys()]) {
      if (this.ignored(file)) this.closeFileWatch(file);
    }
  }

  recheckFileWatch(file: AbsolutePath, st: Stats | undefined): void {
    const watched = this.fileWatchers.get(file);
    if (watched === undefined) return;
    if (!st?.isFile() || st.nlink <= 1) {
      this.closeFileWatch(file);
      return;
    }
    if (st.ino === watched.ino) return;
    this.closeFileWatch(file);
    this.armFileWatch(file, st.ino);
  }

  exclude(paths: readonly AbsolutePath[]): void {
    for (const p of paths) this.forget(p);
  }

  async include(paths: readonly AbsolutePath[]): Promise<void> {
    if (this.closed) return;
    for (const p of paths) {
      if (this.closed) return;
      const st = this.safeLstat(p);
      if (st !== undefined && !this.entries.has(p) && !this.ignored(p)) {
        this.addEntry(p, st, true, st.ino);
      }
    }
    await this.drain();
  }

  private hint(path: AbsolutePath, kind: WatchHint["kind"]): void {
    if (!this.closed) this.listener.onHints([{ path, kind }]);
  }

  private reportError(error: unknown): void {
    if (!this.closed) this.listener.onError(toError(error));
  }

  private reportFileWatchError(error: unknown): void {
    if (!this.closed) this.listener.onError(markFileWatchError(toError(error)));
  }

  private ignored(path: AbsolutePath): boolean {
    return path !== this.root && this.filter.ignored(path);
  }

  private safeLstat(
    path: AbsolutePath,
    onError: (error: unknown) => void = (error) => this.reportError(error),
  ): Stats | undefined {
    try {
      return this.deps.lstatOrNull(path);
    } catch (error) {
      onError(error);
      return undefined;
    }
  }

  private enqueue(dir: AbsolutePath, initial: boolean, ino: number | undefined): void {
    if (this.closed) return;
    const existing = this.queue.get(dir);
    if (existing !== undefined) {
      if (!initial) existing.initial = false;
      if (ino !== undefined) existing.ino = ino;
      return;
    }
    this.queue.set(dir, { initial, ino });
  }

  private scheduleDrain(): void {
    if (!this.closed && (this.activeListing !== null || this.queue.size > 0)) void this.drain();
  }

  private drain(): Promise<void> {
    if (this.drainPromise !== null) return this.drainPromise;
    this.drainPromise = this.runDrain().finally(() => {
      this.drainPromise = null;
      if (!this.closed && (this.activeListing !== null || this.queue.size > 0)) void this.drain();
    });
    return this.drainPromise;
  }

  private async runDrain(): Promise<void> {
    // Reuses StatChunks's single-clock rule and STAT_CHUNK_MS (10 ms) budget so start and
    // event-driven scans yield on setImmediate well inside the 100 ms socket probe window.
    const chunks = new StatChunks({
      clock: this.deps.clock,
      chunkMs: STAT_CHUNK_MS,
      stopped: () => this.closed,
    });
    while (this.activeListing !== null || this.queue.size > 0) {
      if (this.closed) return;
      if (chunks.due()) {
        if (!(await chunks.yieldTurn())) return;
      }
      if (this.activeListing !== null) {
        this.stepListing(this.activeListing);
        continue;
      }
      const next = this.queue.entries().next();
      if (next.done) return;
      const [dir, item] = next.value;
      this.queue.delete(dir);
      if (this.ignored(dir)) {
        this.forget(dir);
        continue;
      }
      this.scanFolder(dir, item.initial, item.ino);
    }
  }

  private forget(path: AbsolutePath): void {
    const own = this.watchers.get(path);
    if (own !== undefined) {
      own.w.close();
      this.watchers.delete(path);
    }
    this.closeFileWatch(path);
    this.entries.delete(path);
    this.queue.delete(path);
    this.refused.delete(path);
    const prefix = childPrefix(path);
    if (
      this.activeListing !== null &&
      (this.activeListing.dir === path || this.activeListing.dir.startsWith(prefix))
    ) {
      this.activeListing = null;
    }
    for (const [dir, watched] of this.watchers) {
      if (!dir.startsWith(prefix)) continue;
      watched.w.close();
      this.watchers.delete(dir);
    }
    for (const [file, watched] of [...this.fileWatchers]) {
      if (!file.startsWith(prefix)) continue;
      this.fileWatchers.delete(file);
      watched.w.close();
    }
    for (const entry of this.entries) {
      if (entry.startsWith(prefix)) this.entries.delete(entry);
    }
    for (const queued of this.queue.keys()) {
      if (queued.startsWith(prefix)) this.queue.delete(queued);
    }
    for (const dir of this.refused) {
      if (dir.startsWith(prefix)) this.refused.delete(dir);
    }
  }

  private closeFileWatch(file: AbsolutePath): void {
    const have = this.fileWatchers.get(file);
    if (have === undefined) return;
    this.fileWatchers.delete(file);
    have.w.close();
  }

  private armFileWatch(file: AbsolutePath, expectedIno: number): void {
    if (this.closed || this.ignored(file)) return;
    let w: DirWatchHandle;
    try {
      w = this.deps.watch(file, { persistent: true }, () => this.onFileEvent(file, w));
    } catch (error) {
      if (isMissing(error)) return;
      if (!isLimitError(error)) this.failedFiles.set(file, expectedIno);
      this.reportFileWatchError(error);
      return;
    }
    if (this.closed) {
      w.close();
      return;
    }
    const st = this.safeLstat(file, (error) => {
      if (!isLimitError(error)) this.failedFiles.set(file, expectedIno);
      this.reportFileWatchError(error);
    });
    if (this.closed || !st?.isFile() || st.ino !== expectedIno || st.nlink <= 1) {
      w.close();
      return;
    }
    w.on("error", (error) => {
      if (this.fileWatchers.get(file)?.w === w) this.reportFileWatchError(error);
    });
    this.fileWatchers.set(file, { w, ino: st.ino });
  }

  private onFileEvent(file: AbsolutePath, source: DirWatchHandle): void {
    if (this.closed || this.fileWatchers.get(file)?.w !== source) return;
    if (this.ignored(file)) {
      this.closeFileWatch(file);
      return;
    }
    this.hint(file, "change");
    if (this.closed || this.fileWatchers.get(file)?.w !== source) return;
    const st = this.safeLstat(file, (error) => this.reportFileWatchError(error));
    if (this.closed || this.fileWatchers.get(file)?.w !== source) return;
    this.recheckFileWatch(file, st);
  }

  /** `true`: watched; `false`: gone/unusable; `"refused"`: ENOSPC/EMFILE (reported once per dir). */
  private watchDir(dir: AbsolutePath, ino: number | undefined): true | false | "refused" {
    if (this.closed) return false;
    const have = this.watchers.get(dir);
    if (have !== undefined) {
      if (ino === undefined || have.ino === ino) return true;
      have.w.close();
      this.watchers.delete(dir);
    }
    if (this.refused.has(dir)) return "refused";
    let w: DirWatchHandle;
    try {
      w = this.deps.watch(dir, { persistent: true }, (_event, name) =>
        this.onFolderEvent(dir, w, name),
      );
    } catch (error) {
      if (isMissing(error)) return false;
      if (isLimitError(error)) {
        this.refused.add(dir);
        this.reportError(error);
        return "refused";
      }
      this.reportError(error);
      return false;
    }
    if (this.closed) {
      w.close();
      return false;
    }
    w.on("error", (error) => {
      if (this.watchers.get(dir)?.w === w) this.reportError(error);
    });
    this.watchers.set(dir, { w, ino });
    return true;
  }

  /**
   * Arms the watch before listing the directory: anything created after the arm is seen either
   * by the listing or by the watch. Never recurses directly; subdirectories go into the queue.
   */
  private scanFolder(folder: AbsolutePath, initial: boolean, ino: number | undefined): void {
    if (this.closed) return;
    let currentIno = ino;
    if (currentIno === undefined) {
      const st = this.safeLstat(folder);
      if (st === undefined) {
        if (!initial && folder !== this.root && this.entries.has(folder)) {
          this.hint(folder, "unlink");
        }
        this.forget(folder);
        return;
      }
      if (!st.isDirectory()) {
        this.forget(folder);
        if (folder !== this.root) {
          this.entries.add(folder);
          if (!initial) this.hint(folder, "change");
        }
        return;
      }
      currentIno = st.ino;
    }
    if (this.watchDir(folder, currentIno) === false) {
      this.forget(folder);
      return;
    }
    let list: readonly Dirent[];
    try {
      list = this.deps.readdirSync(folder, { withFileTypes: true });
    } catch (error) {
      if (isMissing(error)) {
        if (!initial && folder !== this.root && this.entries.has(folder)) {
          this.hint(folder, "unlink");
        }
        this.forget(folder);
      } else {
        this.reportError(error);
      }
      return;
    }
    if (!this.closed && list.length > 0) {
      this.activeListing = { dir: folder, initial, list, index: 0 };
    }
  }

  private stepListing(active: ActiveListing): void {
    const entry = active.list[active.index];
    active.index += 1;
    if (active.index >= active.list.length) this.activeListing = null;
    if (entry === undefined) return;
    const file = join(active.dir, entry.name);
    if (!this.entries.has(file) && !this.ignored(file)) {
      this.addEntry(file, entry, active.initial, undefined);
    }
  }

  private addEntry(
    file: AbsolutePath,
    entry: Pick<Dirent | Stats, "isDirectory">,
    initial: boolean,
    ino: number | undefined,
  ): void {
    this.entries.add(file);
    const isDir = entry.isDirectory();
    if (!initial && (isDir || isGitPath(file))) this.filter.clearNested();
    if (!initial) this.hint(file, "add");
    if (isDir && basename(file) !== ".git") this.enqueue(file, initial, ino);
  }

  private onFolderEvent(folder: AbsolutePath, source: DirWatchHandle, name: string | null): void {
    if (this.closed || this.watchers.get(folder)?.w !== source) return;
    if (name == null) {
      this.onNamelessEvent(folder);
      return;
    }
    const file = join(folder, name);
    if (isGitPath(file)) this.filter.clearNested();
    if (this.ignored(file)) {
      this.closeFileWatch(file);
      return;
    }

    const st = this.safeLstat(file);
    if (!this.entries.has(file)) {
      this.recheckFileWatch(file, st);
      if (st !== undefined) {
        this.addEntry(file, st, false, st.ino);
        this.scheduleDrain();
      }
      return;
    }
    this.onKnownEntryEvent(file, st);
  }

  private onNamelessEvent(folder: AbsolutePath): void {
    if (this.ignored(folder)) return;
    const st = this.safeLstat(folder);
    if (st === undefined) {
      if (folder !== this.root) this.hint(folder, "unlink");
      this.forget(folder);
    } else if (st.isDirectory()) {
      this.enqueue(folder, false, st.ino);
      this.scheduleDrain();
    }
  }

  private onKnownEntryEvent(file: AbsolutePath, st: Stats | undefined): void {
    if (st === undefined) {
      if (this.isTrackedDir(file) || isGitPath(file)) this.filter.clearNested();
      this.hint(file, "unlink");
      this.forget(file);
      return;
    }
    if (st.isDirectory()) {
      this.closeFileWatch(file);
      this.onKnownDirectoryEvent(file, st.ino);
      return;
    }
    if (this.isTrackedDir(file)) {
      this.filter.clearNested();
      this.forget(file);
      this.entries.add(file);
    }
    this.recheckFileWatch(file, st);
    this.hint(file, "change");
  }

  private isTrackedDir(path: AbsolutePath): boolean {
    return this.watchers.has(path) || this.queue.has(path) || this.refused.has(path);
  }

  private onKnownDirectoryEvent(dir: AbsolutePath, ino: number): void {
    if (basename(dir) === ".git") return;
    const have = this.watchers.get(dir);
    if (have !== undefined) {
      if (have.ino === ino) return;
      // Replaced by another directory under the same name: drop the old subtree and re-watch.
      this.filter.clearNested();
      this.forget(dir);
      this.entries.add(dir);
      this.hint(dir, "change");
      this.enqueue(dir, false, ino);
      this.scheduleDrain();
      return;
    }
    const queued = this.queue.get(dir);
    if (queued !== undefined) {
      if (queued.ino === undefined || queued.ino === ino) {
        queued.ino = ino;
        return;
      }
      this.filter.clearNested();
      queued.ino = ino;
      queued.initial = false;
      this.hint(dir, "change");
      return;
    }
    if (this.refused.has(dir)) return;
    // Previously a non-directory entry, now a directory.
    this.filter.clearNested();
    this.hint(dir, "change");
    this.enqueue(dir, false, ino);
    this.scheduleDrain();
  }
}

/**
 * Watches `spec.extraFiles` whose parent directory is not already watched by `DirTree`,
 * using one parent-directory watch filtered by entry name (survives rename-over saves).
 */
class ExtraWatches {
  private closed = false;
  private readonly byDir = new Map<
    AbsolutePath,
    { w: DirWatchHandle; names: Map<string, AbsolutePath> }
  >();
  private readonly refused = new Set<AbsolutePath>();

  constructor(
    private readonly listener: WatchListener,
    private readonly deps: ResolvedDeps,
    private readonly onStat?: (file: AbsolutePath, st: Stats | undefined) => void,
  ) {}

  sync(files: readonly AbsolutePath[], isDirWatched: (dir: AbsolutePath) => boolean): void {
    if (this.closed) return;
    const wanted = new Map<AbsolutePath, Map<string, AbsolutePath>>();
    for (const file of files) {
      const dir = dirname(file);
      if (isDirWatched(dir)) continue;
      let names = wanted.get(dir);
      if (names === undefined) {
        names = new Map();
        wanted.set(dir, names);
      }
      names.set(basename(file), file);
    }
    for (const [dir, entry] of this.byDir) {
      if (!wanted.has(dir)) {
        entry.w.close();
        this.byDir.delete(dir);
      }
    }
    for (const dir of this.refused) {
      if (!wanted.has(dir)) this.refused.delete(dir);
    }
    for (const [dir, names] of wanted) {
      const existing = this.byDir.get(dir);
      if (existing !== undefined) {
        existing.names = names;
        continue;
      }
      if (!this.refused.has(dir)) this.openDir(dir, names);
    }
  }

  close(): void {
    this.closed = true;
    for (const { w } of this.byDir.values()) w.close();
    this.byDir.clear();
    this.refused.clear();
  }

  private openDir(dir: AbsolutePath, names: Map<string, AbsolutePath>): void {
    let w: DirWatchHandle;
    try {
      w = this.deps.watch(dir, { persistent: true }, (_event, name) => this.onEvent(dir, w, name));
    } catch (error) {
      if (isMissing(error)) return;
      if (isLimitError(error)) this.refused.add(dir);
      if (!this.closed) this.listener.onError(toError(error));
      return;
    }
    if (this.closed) {
      w.close();
      return;
    }
    w.on("error", (error) => {
      if (!this.closed && this.byDir.get(dir)?.w === w) {
        this.listener.onError(toError(error));
      }
    });
    this.byDir.set(dir, { w, names });
  }

  private onEvent(dir: AbsolutePath, source: DirWatchHandle, name: string | null): void {
    if (this.closed) return;
    const entry = this.byDir.get(dir);
    if (entry?.w !== source) return;
    if (name == null) {
      const hints: WatchHint[] = [];
      for (const file of entry.names.values()) {
        hints.push({ path: file, kind: this.kindOf(file) });
      }
      if (!this.closed && hints.length > 0) this.listener.onHints(hints);
      return;
    }
    const hit = entry.names.get(name);
    if (hit === undefined) return;
    const kind = this.kindOf(hit);
    if (!this.closed) this.listener.onHints([{ path: hit, kind }]);
  }

  private kindOf(file: AbsolutePath): WatchHint["kind"] {
    try {
      const st = this.deps.lstatOrNull(file);
      this.onStat?.(file, st);
      return st === undefined ? "unlink" : "change";
    } catch (error) {
      if (!this.closed) this.listener.onError(toError(error));
      return "change";
    }
  }
}

/**
 * Directory-only Linux watcher backend (spec 025, row 025-37).
 *
 * Keeps one `fs.watch` per directory instead of per file, changes exclusions in place, and
 * drains scans in `STAT_CHUNK_MS` chunks so start never blocks the event loop.
 */
export function createDirBackend(deps?: DirBackendDeps): WatcherBackend {
  const resolved = resolveDeps(deps);
  return {
    name: "dir",
    async watch(
      spec: WatchSpec,
      listener: WatchListener,
      options?: WatchOptions,
    ): Promise<WatchSubscription> {
      const signal = options?.signal;
      let current = spec;
      const filter = new Filter(spec);
      const tree = new DirTree(spec.root, filter, listener, resolved);
      const extras = new ExtraWatches(listener, resolved, (file, st) =>
        tree.recheckFileWatch(file, st),
      );
      let closed = false;

      const closeAll = (): void => {
        if (closed) return;
        closed = true;
        tree.close();
        extras.close();
      };

      if (signal?.aborted) {
        closeAll();
        return {
          async update(): Promise<void> {},
          watchFiles(): void {},
          async close(): Promise<void> {},
        };
      }

      const onAbort = (): void => {
        closeAll();
      };
      signal?.addEventListener("abort", onAbort, { once: true });
      try {
        await tree.start();
      } finally {
        signal?.removeEventListener("abort", onAbort);
      }

      if (closed || signal?.aborted) {
        closeAll();
        return {
          async update(): Promise<void> {},
          watchFiles(): void {},
          async close(): Promise<void> {},
        };
      }

      extras.sync(spec.extraFiles, (dir) => tree.hasWatch(dir));

      return {
        async update(next: WatchSpec): Promise<void> {
          if (closed) return;
          const before = current;
          current = next;
          filter.set(next);
          const nowExcluded = next.excluded.filter((p) => !before.excluded.includes(p));
          const noLongerExcluded = before.excluded.filter((p) => !next.excluded.includes(p));
          if (nowExcluded.length > 0) tree.exclude(nowExcluded);
          tree.dropIgnoredFiles();
          if (noLongerExcluded.length > 0) await tree.include(noLongerExcluded);
          if (!closed) extras.sync(next.extraFiles, (dir) => tree.hasWatch(dir));
        },
        watchFiles(files: ReadonlyMap<AbsolutePath, number>): void {
          if (!closed) tree.watchFiles(files);
        },
        async close(): Promise<void> {
          closeAll();
        },
      };
    },
  };
}

export const dirBackend: WatcherBackend = createDirBackend();
