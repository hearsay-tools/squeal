import type { EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { FileHash } from "../types/keys.js";
import type { FileHashRepo } from "../types/store.js";
import type { FileHashRecord } from "../types/store-records.js";
import type { FileStat } from "../types/watcher.js";

/**
 * How close to the time of hashing a file's mtime may be before the stat is
 * not trusted to show the next write. A second write of the same size inside
 * one filesystem timestamp tick leaves the stat unchanged; git calls this
 * "racy". Linux filesystems tick in a few milliseconds, FAT and HFS+ in one or
 * two seconds.
 */
export const RACY_WINDOW_MS = 2_000;

/** Spec 001 D3: a cache entry is reused only while all four stat fields are equal. */
export function sameStat(a: FileStat, b: FileStat): boolean {
  return (
    a.mtimeMs === b.mtimeMs && a.ctimeMs === b.ctimeMs && a.size === b.size && a.inode === b.inode
  );
}

/**
 * Row 011-204: the stat stored with the hash of a file that never settled,
 * whose stat moved across each of a pass's reads, so a write may have
 * followed the last read. No file has a negative ctime (the kernel sets it at
 * each change), so no stat equals it, and every later reconciliation and
 * stability check hashes the entry again, after a restart too: the store
 * keeps it, unlike the racy mark (review 0.1.310 B1). A touch check counts
 * it as touched (review 0.1.310-r2 N1). Size and inode stay the file's.
 */
export function unknownStat(stat: FileStat): FileStat {
  return { mtimeMs: -1, ctimeMs: -1, size: stat.size, inode: stat.inode };
}

/** True for `unknownStat`'s stat: its entry is hashed again, whatever the file's stat, and is touched. */
export function isUnknownStat(stat: FileStat): boolean {
  return stat.ctimeMs < 0;
}

/** True when `stat` was taken so close to `hashedAt` that a same-size rewrite could hide behind it. */
export function isRacy(stat: FileStat, hashedAt: EpochMs): boolean {
  return hashedAt - stat.mtimeMs < RACY_WINDOW_MS;
}

/** One stat cache change computed by reconciliation, written by `StatCache.flush`. */
export type CacheUpdate =
  | { readonly kind: "set"; readonly record: FileHashRecord; readonly racy: boolean }
  | { readonly kind: "delete"; readonly path: RelativePath };

/**
 * In-memory stat cache of one worktree, persisted through `FileHashRepo`.
 *
 * Spec 001 D3: "a stat cache `path -> (mtime, ctime, size, inode, hash)`".
 * Entries marked racy are re-hashed the next time they are reconciled, even if
 * their stat is unchanged. The mark is in-memory only, so entries loaded from
 * the store are trusted. That is wrong only if a daemon hashed a file and then
 * stopped within one timestamp tick of a same-size rewrite.
 *
 * `hashOf` is tri-state (`HashSource`). A path is known absent once a
 * reconciliation or a seed looked for it and found no file; that mark is
 * in-memory only, because `FileHashRepo` stores files, not absences. Every
 * other path without an entry is untracked: nothing watches it, so its hash
 * is unknown. Spec 001 D2: "A test file is never keyed while any of its
 * closure paths is untracked by the stat cache."
 */
export class StatCache {
  private readonly entries = new Map<RelativePath, FileHashRecord>();
  private readonly absent = new Set<RelativePath>();
  private readonly racy = new Set<RelativePath>();
  private readonly upserted = new Set<RelativePath>();
  private readonly removed = new Set<RelativePath>();
  /**
   * Row 025-65 (review 025-w20 B1): the held paths. While a path is held,
   * every flush stores its entry with `unknownStat`, its hash kept, whatever
   * stat it holds in memory. The next load reads that entry as touched
   * (`touchedUnchanged`), so a touch a start found survives a failed walk, a
   * close and a crash. Add a path before the flush that writes its new stat;
   * whoever ends the hold deletes it here and stores the entry itself
   * (`answerTouched`). A field, not methods: the key-format alarm's cases
   * run no start that answers a touch.
   */
  readonly held = new Set<RelativePath>();

  constructor(records: Iterable<FileHashRecord> = []) {
    for (const record of records) this.entries.set(record.path, record);
  }

  static load(repo: FileHashRepo, worktreeId: WorktreeId): StatCache {
    return new StatCache(repo.list(worktreeId));
  }

  get size(): number {
    return this.entries.size;
  }

  get(path: RelativePath): FileHashRecord | undefined {
    return this.entries.get(path);
  }

  /** The file's hash, `null` when it is known to be absent, `undefined` when untracked. */
  hashOf(path: RelativePath): FileHash | null | undefined {
    const entry = this.entries.get(path);
    if (entry) return entry.hash;
    return this.absent.has(path) ? null : undefined;
  }

  isRacy(path: RelativePath): boolean {
    return this.racy.has(path);
  }

  /** Paths with a file. Known-absent paths are not listed. */
  paths(): IterableIterator<RelativePath> {
    return this.entries.keys();
  }

  set(record: FileHashRecord, options: { racy?: boolean } = {}): void {
    this.entries.set(record.path, record);
    this.absent.delete(record.path);
    if (options.racy) this.racy.add(record.path);
    else this.racy.delete(record.path);
    this.upserted.add(record.path);
    this.removed.delete(record.path);
  }

  /** Records that `path` has no file: drops its entry and marks it known absent. */
  delete(path: RelativePath): void {
    this.absent.add(path);
    if (!this.entries.delete(path)) return;
    this.racy.delete(path);
    this.upserted.delete(path);
    this.removed.add(path);
  }

  /** `record` as the store keeps it: a held path's with `unknownStat` (`held`). */
  private stored(record: FileHashRecord): FileHashRecord {
    return this.held.has(record.path) ? { ...record, ...unknownStat(record) } : record;
  }

  /**
   * Writes the entries changed since the last flush or load, plus `updates`,
   * then applies `updates` in memory. If a write throws, memory and the
   * pending changes are as before, so a rolled-back transaction leaves the
   * cache matching the store and the next reconciliation sees the same
   * changes again.
   */
  flush(repo: FileHashRepo, worktreeId: WorktreeId, updates: readonly CacheUpdate[] = []): void {
    const upserts = new Map<RelativePath, FileHashRecord>();
    const removals = new Set<RelativePath>(this.removed);
    for (const path of this.upserted) upserts.set(path, this.entries.get(path) as FileHashRecord);
    for (const update of updates) {
      if (update.kind === "set") {
        upserts.set(update.record.path, update.record);
        removals.delete(update.record.path);
      } else {
        upserts.delete(update.path);
        if (this.entries.has(update.path)) removals.add(update.path);
      }
    }
    if (upserts.size > 0) {
      repo.upsertMany(
        worktreeId,
        [...upserts.values()].map((record) => this.stored(record)),
      );
    }
    if (removals.size > 0) repo.removeMany(worktreeId, [...removals]);

    for (const update of updates) {
      if (update.kind === "set") this.set(update.record, { racy: update.racy });
      else this.delete(update.path);
    }
    this.upserted.clear();
    this.removed.clear();
  }
}
