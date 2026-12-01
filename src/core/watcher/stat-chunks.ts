import { lstatSync as nodeLstatSync, type Stats } from "node:fs";
import { lstat as nodeLstat } from "node:fs/promises";
import { join } from "node:path";
import { mapConcurrent } from "../fs/concurrency.js";
import { isMissing } from "../fs/errors.js";
import { toAbsolute } from "../fs/paths.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import { selfAndAncestors } from "./paths.js";

/**
 * Synchronous stat chunk budget. A hook's liveness probe waits 100 ms for the daemon's socket
 * (spec 001 D9, `SOCKET_TIMEOUT_MS` in `src/harness/shared/ensure.ts`), so yielding after 10 ms
 * keeps an order of magnitude of headroom; the heartbeat (5 s) and `LEASE_TTL_MS` (5 s) sit far
 * above it.
 */
export const STAT_CHUNK_MS = 10;

export type LstatSyncFn = (path: AbsolutePath) => Stats;
export type LstatAsyncFn = (path: AbsolutePath) => Promise<Stats>;

export interface StatChunksOptions {
  /** Monotonic millisecond clock; defaults to `performance.now`. */
  readonly clock?: () => number;
  /** Synchronous `lstat` override for tests; defaults to `node:fs`'s `lstatSync`. */
  readonly lstatSync?: LstatSyncFn;
  /** Asynchronous `lstat` override for tests; defaults to `node:fs/promises`'s `lstat`. */
  readonly lstat?: LstatAsyncFn;
  /** Checked before work and after every yield; returning true ends the pass early. */
  readonly stopped?: () => boolean;
  /** Chunk bound in milliseconds; defaults to `STAT_CHUNK_MS`. */
  readonly chunkMs?: number;
}

/**
 * Runs synchronous `lstat` calls without awaiting per path, yielding on `setImmediate` once
 * `STAT_CHUNK_MS` has elapsed since the current chunk began. Checks `stopped()` at each yield,
 * and switches the rest of the pass to asynchronous `lstat` once any single synchronous call
 * takes longer than the bound.
 */
export class StatChunks {
  private readonly clock: () => number;
  private readonly customLstatSync: LstatSyncFn | undefined;
  private readonly lstatAsyncFn: LstatAsyncFn;
  private readonly isStopped: () => boolean;
  private readonly chunkMs: number;
  private chunkStart: number;
  private fallback = false;
  private yieldCount = 0;

  constructor(options: StatChunksOptions = {}) {
    this.clock = options.clock ?? (() => performance.now());
    this.customLstatSync = options.lstatSync;
    this.lstatAsyncFn = options.lstat ?? ((path) => nodeLstat(path));
    this.isStopped = options.stopped ?? (() => false);
    this.chunkMs = options.chunkMs ?? STAT_CHUNK_MS;
    this.chunkStart = this.clock();
  }

  /** True once a single synchronous call took longer than the chunk bound. */
  get fellBack(): boolean {
    return this.fallback;
  }

  /** True when the caller asked the pass to stop. */
  get stopped(): boolean {
    return this.isStopped();
  }

  /** Number of `setImmediate` yields taken so far. */
  get yields(): number {
    return this.yieldCount;
  }

  /** Resets the chunk start clock (use after an external `await` such as git or `readdir`). */
  resetChunk(): void {
    this.chunkStart = this.clock();
  }

  /** True when at least `chunkMs` has passed since the current chunk began. */
  due(): boolean {
    return this.clock() - this.chunkStart >= this.chunkMs;
  }

  /**
   * Synchronous `lstat`: `ENOENT` and `ENOTDIR` return `null`, any other error propagates.
   * Marks the rest of the pass for asynchronous `lstat` if this single call took longer than
   * `chunkMs`.
   */
  lstatOrNullSync(abs: AbsolutePath): Stats | null {
    const before = this.clock();
    try {
      const stats = this.customLstatSync
        ? this.customLstatSync(abs)
        : (nodeLstatSync(abs, { throwIfNoEntry: false }) ?? null);
      if (this.clock() - before > this.chunkMs) this.fallback = true;
      return stats;
    } catch (error) {
      if (this.clock() - before > this.chunkMs) this.fallback = true;
      if (isMissing(error)) return null;
      throw error;
    }
  }

  /** Asynchronous `lstat` with the same missing/error handling as `lstatOrNullSync`. */
  async lstatOrNullAsync(abs: AbsolutePath): Promise<Stats | null> {
    try {
      return await this.lstatAsyncFn(abs);
    } catch (error) {
      if (isMissing(error)) return null;
      throw error;
    }
  }

  /**
   * Yields once on `setImmediate`, resets the chunk start clock, and returns `false` when
   * `stopped()` is true. Callers await this only when `due()` is true.
   */
  async yieldTurn(): Promise<boolean> {
    this.yieldCount += 1;
    await nextImmediate();
    this.chunkStart = this.clock();
    return !this.isStopped();
  }

  /**
   * Stats every path in `paths`, preserving order. Runs synchronously without awaiting per path,
   * yielding on `setImmediate` when `due()`, stopping early when `stopped()` returns true (which
   * returns `null`), and switching any remaining paths to asynchronous `lstat` once a single call
   * takes longer than `chunkMs`.
   */
  async statMany(paths: readonly AbsolutePath[]): Promise<(Stats | null)[] | null> {
    if (this.isStopped()) return null;
    if (paths.length === 0) return [];
    if (this.fallback) return this.statManyAsync(paths);

    const results = new Array<Stats | null>(paths.length);
    this.chunkStart = this.clock();
    let i = 0;
    for (; i < paths.length; i++) {
      results[i] = this.lstatOrNullSync(paths[i] as AbsolutePath);
      if (this.fallback) {
        i += 1;
        break;
      }
      if (i + 1 < paths.length && this.due()) {
        if (!(await this.yieldTurn())) return null;
      }
    }
    if (i < paths.length) {
      if (this.isStopped()) return null;
      const rest = await this.statManyAsync(paths.slice(i));
      if (rest === null) return null;
      for (let j = 0; j < rest.length; j++) results[i + j] = rest[j] as Stats | null;
    }
    return results;
  }

  private async statManyAsync(paths: readonly AbsolutePath[]): Promise<(Stats | null)[] | null> {
    const results = await mapConcurrent(paths, async (abs) => {
      if (this.isStopped()) return null;
      return this.lstatOrNullAsync(abs);
    });
    return this.isStopped() ? null : results;
  }
}

function nextImmediate(): Promise<void> {
  return new Promise((resolve) => setImmediate(resolve));
}

/** True when `<dir>/.git` exists (file or directory); `ENOENT`/`ENOTDIR` are false, other errors throw. */
export function hasGitEntrySync(dir: AbsolutePath): boolean {
  try {
    return nodeLstatSync(join(dir, ".git"), { throwIfNoEntry: false }) !== undefined;
  } catch (error) {
    if (isMissing(error)) return false;
    throw error;
  }
}

/**
 * Synchronous per-pass cache of "does this directory hold a `.git` entry". Lives here (outside
 * `git-layout.ts` and the key-path `NestedRepoProbe`) so only `candidatesForReconcile` and
 * `candidatesFromHints` reach it.
 */
export class SyncNestedRepoProbe {
  private readonly cache = new Map<RelativePath, boolean>();

  constructor(private readonly root: AbsolutePath) {}

  /** True when `rel`, or a directory above it below the root, holds a `.git` entry. */
  isInside(rel: RelativePath): boolean {
    for (const dir of selfAndAncestors(rel)) {
      let hit = this.cache.get(dir);
      if (hit === undefined) {
        hit = hasGitEntrySync(toAbsolute(this.root, dir));
        this.cache.set(dir, hit);
      }
      if (hit) return true;
    }
    return false;
  }
}
