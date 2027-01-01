import { readdir } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { mapConcurrent } from "../../core/fs/concurrency.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { isRacy, sameStat } from "../../core/hash/stat-cache.js";
import type { AbsolutePath, EpochMs } from "../../core/types/common.js";
import type { FileStat } from "../../core/types/watcher.js";
import type { observeSetup } from "./env-loaded.js";
import { changedBefore, missingSince, readStamp, statOrNull } from "./stamp.js";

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
      const read = await readStamp(file, true).catch((error: unknown) => {
        if (!/^\.env(?:\.|$)/.test(basename(file))) throw error;
        deferred.set(file, error);
        return null;
      });
      if (read !== null) stamps.set(file, { ...read, hashedAt });
    });
    return new ConfigStamps(takenAt, deferred, stamps);
  }

  /** Only root files pre-stamped before createVitest. An earlier instance or
   * imported package in this process can hold a value too, so require evidence
   * back to process start. An absent path needs its parent to vouch for it. */
  async loaded(
    root: string,
    files: ReadonlySet<string>,
    start: ReturnType<ReturnType<typeof observeSetup>>,
    reads: ReadonlySet<string> = new Set(),
  ) {
    const { since, previous, loaded } = start;
    if (since === undefined) return loaded;
    const at = previous ? this.takenAt : since;
    for (const file of files) {
      const named = dirname(file) === root && basename(file).startsWith(".env");
      if (!named && !reads.has(file)) continue;
      const before = this.stamps.get(file);
      if (!before) {
        const found = await unstamped(file, { at, since: reads.has(file) ? since : null });
        if (found !== undefined && (!previous || previous.get(file) === found))
          loaded.set(file, found);
      } else if (
        (!previous || previous.get(file) === before.hash) &&
        changedBefore(before.stat, at) &&
        changedBefore({ ...before.stat, ctimeMs: before.stat.mtimeMs }, at)
      ) {
        const after = await readStamp(file, true);
        if (after?.hash === before.hash && sameStat(before.stat, after.stat))
          loaded.set(file, before.hash);
      }
    }
    return loaded;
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
      return (
        isRacy(stamp.stat, stamp.hashedAt) && (await readStamp(file, true))?.hash !== stamp.hash
      );
    });
    return list.filter((_, i) => moved[i]).sort();
  }
}

/** What a file that nobody stamped surely held: nothing since `at`, or (a read that the
 * first start learned of) the bytes that are there since before the process. */
async function unstamped(
  file: string,
  { at, since }: { at: number; since: number | null },
): Promise<string | null | undefined> {
  const stat = await statOrNull(file);
  if (stat === null) return missingSince(file, at) ? null : undefined;
  if (since === null || !changedBefore(stat, since)) return undefined;
  return (await readStamp(file, true))?.hash;
}

async function rootInputs(paths: WorktreePaths): Promise<AbsolutePath[]> {
  const entries = await readdir(paths.root, { withFileTypes: true });
  return entries
    .filter((e) => e.isFile() && ROOT_INPUT.test(e.name))
    .map((e) => join(paths.root, e.name) as AbsolutePath);
}
