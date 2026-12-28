import { createHash } from "node:crypto";
import { lstat, readFile } from "node:fs/promises";
import { dirname } from "node:path";
import { isMissing } from "../../core/fs/errors.js";
import { lstatOrNull } from "../../core/fs/git-layout.js";
import { blobHash } from "../../core/hash/blob.js";
import { RACY_WINDOW_MS } from "../../core/hash/stat-cache.js";
import type { AbsolutePath, EpochMs } from "../../core/types/common.js";
import type { FileStat } from "../../core/types/watcher.js";

/* What is on disk of one file, for `SourceStamps` and `ConfigStamps`. */

/**
 * The kernel stamps a write from a clock that lags by under a tick (a few
 * milliseconds); a filesystem that keeps whole seconds, by up to two.
 */
const COARSE_TICK_MS = 20;

/** True when the file's last change, by `stat`, came before `at`. */
export function changedBefore(stat: FileStat, at: EpochMs): boolean {
  const wholeSeconds = stat.ctimeMs % 1000 === 0 && stat.mtimeMs % 1000 === 0;
  return stat.ctimeMs < at - (wholeSeconds ? RACY_WINDOW_MS : COARSE_TICK_MS);
}

/** The stat, then the bytes' hash; `null` when the file is gone. */
export async function readStamp(
  file: AbsolutePath,
  blob = false,
): Promise<{ stat: FileStat; hash: string } | null> {
  const stat = await statOrNull(file);
  if (stat === null) return null;
  try {
    const bytes = await readFile(file);
    return {
      stat,
      hash: blob ? blobHash(bytes, "sha1") : createHash("sha1").update(bytes).digest("hex"),
    };
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}

export async function statOrNull(file: AbsolutePath): Promise<FileStat | null> {
  try {
    const s = await lstat(file);
    return { mtimeMs: s.mtimeMs, ctimeMs: s.ctimeMs, size: s.size, inode: s.ino };
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}

/**
 * Row 032-772: true when `file`, which is missing now, was missing at `at`
 * too. Whatever makes, moves or removes it writes the nearest folder there
 * is, so that folder has not changed since. A link may lead elsewhere by now.
 */
export function missingSince(file: AbsolutePath, at: EpochMs): boolean {
  let dir = dirname(file);
  let stat = lstatOrNull(dir);
  while (stat === null && dir !== dirname(dir)) {
    dir = dirname(dir);
    stat = lstatOrNull(dir);
  }
  return stat?.isDirectory() === true && changedBefore({ ...stat, inode: stat.ino }, at);
}
