import { dirname } from "node:path";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { RecordedFile } from "./read.js";

/*
 * Row 032-1424: what a test can know of the names beside a folder that it made up or made new, and
 * may leave behind. Names are compared as on a disk that takes `Out` for `out`.
 */

/** The folders of which the run can have seen names that no field of the row tells. */
function hiddenOf(entry: RecordedFile): Set<string> {
  const hidden = new Set<string>();
  for (const dir of entry.listed) if (entry.written.has(dir)) hidden.add(dir.toLowerCase());
  for (const dir of entry.shown) hidden.add(dir.toLowerCase());
  return hidden;
}

/** More names than this are not told. */
const MOST_BESIDE = 64;

/** What the test knows of the folders around `made`, if the row can say all of it (032-1424). */
export function besideOf(
  made: readonly RelativePath[],
  entry: RecordedFile,
  paths: WorktreePaths,
): RelativePath[] | undefined {
  const own = new Set(made.map((path) => paths.toAbsolute(path).toLowerCase()));
  const folders = new Set([...own].map((path) => dirname(path)).filter((dir) => !own.has(dir)));
  const hidden = hiddenOf(entry);
  for (const dir of [...entry.listed, ...entry.recursive]) hidden.add(dir.toLowerCase());
  const random = new Set([...entry.temporary].map((path) => path.toLowerCase()));
  for (const folder of folders)
    for (let dir = folder; dir !== dirname(dir); dir = dirname(dir))
      if (hidden.has(dir)) return undefined;
  const out = new Map<string, RelativePath>();
  for (const names of [entry.paths, entry.missed, entry.modules, entry.listed, entry.written]) {
    for (let abs of names) {
      for (let up = dirname(abs); up !== abs; abs = up as AbsolutePath, up = dirname(up)) {
        const name = abs.toLowerCase();
        if (!folders.has(dirname(name)) || own.has(name) || random.has(name)) continue;
        const path = paths.toRelative(abs);
        if (path !== null) out.set(name, path);
        if (out.size > MOST_BESIDE) return undefined;
      }
    }
  }
  return [...out.values()].sort(compare);
}

/**
 * Is there nothing that can have shown the run a name beside one of `temporary`, and that the row
 * leaves out (032-1424)? That is a listing of a folder above it that the run also wrote, and each
 * of `shown`. On a disk that takes `Out` for `out` both names are one folder.
 */
export function isUnshown(
  temporary: readonly RelativePath[],
  entry: RecordedFile,
  paths: WorktreePaths,
): boolean {
  const hidden = hiddenOf(entry);
  if (hidden.size === 0) return true;
  const own = new Set(temporary.map((path) => paths.toAbsolute(path).toLowerCase()));
  for (const path of own) {
    const above: string[] = [];
    for (let dir = dirname(path); dir !== dirname(dir); dir = dirname(dir)) above.push(dir);
    // What lies in a folder of the run's own says nothing of another run.
    if (!above.some((dir) => own.has(dir)) && above.some((dir) => hidden.has(dir))) return false;
  }
  return true;
}
