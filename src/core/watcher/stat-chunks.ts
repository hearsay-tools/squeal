import { lstatSync as nodeLstatSync, type Stats } from "node:fs";
import { lstat as nodeLstat } from "node:fs/promises";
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
 *
 * Single clock rule: the bound is measured from the last real yield of the pass (the `setImmediate`
 * in `StatChunks.yieldTurn`) to the next, across every phase and every `await`. `chunkStart` is set
 * only when `StatChunks` is constructed and restarted only inside `yieldTurn`, so elapsed time
 * carries across git calls, `readdir`, `checkIgnored`, `isLinkedDir` and empty awaits; any phase
 * that starts with the chunk already due yields before its next synchronous read.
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

  /** True when at least `chunkMs` has passed since the last yield (or pass start). */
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
    let i = 0;
    for (; i < paths.length; i++) {
      if (this.due()) {
        if (!(await this.yieldTurn())) return null;
      }
      results[i] = this.lstatOrNullSync(paths[i] as AbsolutePath);
      if (this.fallback) {
        i += 1;
        break;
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

/**
 * Single pass- or batch-owned cache of "does this directory hold a `.git` entry".
 *
 * Every `.git` probe goes through the pass's `StatChunks` (same clock, injected `lstatSync`,
 * chunk yield budget, stop check and slow-call async fallback as file stats). First-read answers
 * stay in `cache` across hint filtering, stat loops, directory/linked walks and async fallback.
 */
export class NestedRepoMemo {
  private readonly cache = new Map<RelativePath, boolean>();
  private readonly inflight = new Map<RelativePath, Promise<boolean>>();

  constructor(
    private readonly root: AbsolutePath,
    private readonly chunks: StatChunks,
  ) {}

  /**
   * Synchronous fast path with zero `await`s: walks `selfAndAncestors(rel)` against `cache` and
   * `chunks.lstatOrNullSync`. Returns `null` when the chunk is due before an uncached ancestor
   * read or when a slow call switched `chunks` to async; the caller then awaits `isInsideAsync`
   * over this same `cache`.
   */
  tryIsInsideSync(rel: RelativePath): boolean | null {
    if (this.chunks.fellBack) return null;
    for (const dir of selfAndAncestors(rel)) {
      const cached = this.cache.get(dir);
      if (cached !== undefined) {
        if (cached) return true;
        continue;
      }
      if (this.chunks.due()) return null;
      const present = this.chunks.lstatOrNullSync(toAbsolute(this.root, `${dir}/.git`)) !== null;
      this.cache.set(dir, present);
      if (present) return true;
      if (this.chunks.fellBack) return null;
    }
    return false;
  }

  /**
   * Continuation when `tryIsInsideSync` returned `null`, and the probe used under async fallback.
   * Reuses `cache`, yields on `setImmediate` when `chunks.due()` between sync ancestor reads,
   * switches remaining ancestors to `chunks.lstatOrNullAsync` once `chunks.fellBack` is true,
   * and returns `null` if `chunks.stopped` becomes true.
   */
  async isInsideAsync(rel: RelativePath): Promise<boolean | null> {
    for (const dir of selfAndAncestors(rel)) {
      const cached = this.cache.get(dir);
      if (cached !== undefined) {
        if (cached) return true;
        continue;
      }
      if (this.chunks.fellBack) {
        const present = await this.probeDirAsync(dir);
        if (this.chunks.stopped) return null;
        if (present) return true;
        continue;
      }
      if (this.chunks.due()) {
        if (!(await this.chunks.yieldTurn())) return null;
      }
      const present = this.chunks.lstatOrNullSync(toAbsolute(this.root, `${dir}/.git`)) !== null;
      this.cache.set(dir, present);
      if (present) return true;
    }
    return false;
  }

  private probeDirAsync(dir: RelativePath): Promise<boolean> {
    const existing = this.inflight.get(dir);
    if (existing) return existing;
    const pending = this.chunks
      .lstatOrNullAsync(toAbsolute(this.root, `${dir}/.git`))
      .then((st) => {
        const present = st !== null;
        this.cache.set(dir, present);
        return present;
      });
    this.inflight.set(dir, pending);
    return pending;
  }
}
