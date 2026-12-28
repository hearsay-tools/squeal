import { readdir } from "node:fs/promises";
import { basename, join } from "node:path";
import { mapConcurrent } from "../../core/fs/concurrency.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { isRacy, sameStat } from "../../core/hash/stat-cache.js";
import type { AbsolutePath, EpochMs } from "../../core/types/common.js";
import type { FileStat } from "../../core/types/watcher.js";
import { changedBefore, readStamp, statOrNull } from "./stamp.js";

/** At the root: a script, where config files and what they import usually sit, or an env file. */
const ROOT_INPUT = /\.[cm]?[jt]sx?$|^\.env(?:\.|$)/;

interface Stamp {
  readonly stat: FileStat;
  readonly hash: string;
  readonly hashedAt: EpochMs;
}

/**
 * Task 001-157: a Vitest instance reads its config files once, as it is
 * created, and never through a plugin container, so `SourceStamps` cannot
 * stamp them. These stamps are taken before `createVitest` reads them: the
 * last instance's config files, and the scripts at the root, which is where
 * a first instance's usually are. After creation, `unsure` names each
 * config file the instance may have read other bytes of than those on disk:
 * stamped and moved since, or not stamped and changed since the stamps
 * were taken.
 */
export class ConfigStamps {
  private constructor(
    private readonly takenAt: EpochMs,
    private readonly deferred: ReadonlyMap<AbsolutePath, unknown>,
    private readonly stamps: ReadonlyMap<AbsolutePath, Stamp>,
  ) {}

  static async take(
    paths: WorktreePaths,
    known: Iterable<AbsolutePath>,
    now: () => EpochMs = Date.now,
  ): Promise<ConfigStamps> {
    const takenAt = now();
    const files = new Set([...known, ...(await rootInputs(paths))]);
    const deferred = new Map<AbsolutePath, unknown>();
    const stamps = new Map<AbsolutePath, Stamp>();
    await mapConcurrent([...files], async (file) => {
      const hashedAt = now();
      // Until Vitest resolves the mode, some root env files are only guesses.
      const read = await readStamp(file).catch((error: unknown) => {
        if (!/^\.env(?:\.|$)/.test(basename(file))) throw error;
        deferred.set(file, error);
        return null;
      });
      if (read !== null) stamps.set(file, { ...read, hashedAt });
    });
    return new ConfigStamps(takenAt, deferred, stamps);
  }

  /** `optional`: files that need not be there, so one that never was is sure (row 032-1096). */
  async unsure(
    files: Iterable<AbsolutePath>,
    optional: ReadonlySet<AbsolutePath> = new Set(),
  ): Promise<AbsolutePath[]> {
    const list = [...new Set([...files, ...optional])];
    const moved = await mapConcurrent(list, async (file) => {
      if (this.deferred.has(file)) throw this.deferred.get(file);
      const stat = await statOrNull(file);
      const stamp = this.stamps.get(file);
      if (stat === null) return stamp !== undefined || !optional.has(file);
      if (!stamp) return !changedBefore(stat, this.takenAt);
      if (!sameStat(stat, stamp.stat)) return true;
      return isRacy(stamp.stat, stamp.hashedAt) && (await readStamp(file))?.hash !== stamp.hash;
    });
    return list.filter((_, i) => moved[i]).sort();
  }
}

async function rootInputs(paths: WorktreePaths): Promise<AbsolutePath[]> {
  const entries = await readdir(paths.root, { withFileTypes: true });
  return entries
    .filter((e) => e.isFile() && ROOT_INPUT.test(e.name))
    .map((e) => join(paths.root, e.name) as AbsolutePath);
}
