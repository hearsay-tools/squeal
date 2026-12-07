import { createHash } from "node:crypto";
import {
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import type { Store } from "../types/store.js";
import { storePathsOf } from "./store.js";

/*
 * Spec 018 D11 as amended 2026-12-05 (row 018-79): the export an import
 * came from is kept beside the store, `exports/<sha-256 of the file>`, so a
 * worktree re-keys it for itself later (another worktree imported it
 * first, or one of its lists changed) without fetching it again. The
 * files have their own end of life, apart from the store's prune of its
 * import rows (row 018-85, `prune-imports.ts`): the newest `KEPT_EXPORTS`
 * files stay and older ones go when a newer one is kept; a worktree whose
 * export went fetches it again (`rekey-here.ts`, review 0.1.754 B2).
 * Review 0.1.754 S1 and S2: a keep that fails or is cut off leaves its
 * partial file for at most `PARTIAL_AGE_MS`, and an `exports` that is a
 * symbolic link is neither written, read nor pruned, so nothing is kept
 * outside the Squeal directory.
 */

/** How many exports stay kept: one per main commit worktrees start from (about 8.3 MB each for Squawk). */
export const KEPT_EXPORTS = 8;

/**
 * How old a partial file is when no live writer holds it any more: a keep
 * writes about 8.3 MB in well under a second, so ten minutes leaves room
 * for a slow disk.
 */
export const PARTIAL_AGE_MS = 10 * 60_000;

/** The folder of kept exports; `null` for a store without paths (a test's fake). */
function folderOf(store: Store): string | null {
  const paths = storePathsOf(store);
  return paths === null ? null : join(paths.dir, "exports");
}

/** Whether `folder` is a symbolic link: kept exports stay inside the Squeal directory. */
function linked(folder: string): boolean {
  try {
    return lstatSync(folder).isSymbolicLink();
  } catch {
    return false;
  }
}

/** The folder of kept exports to read, when it is not a symbolic link. */
function readFolderOf(store: Store): string | null {
  const folder = folderOf(store);
  return folder === null || linked(folder) ? null : folder;
}

const HASH = /^[0-9a-f]{64}$/;
const PARTIAL = /^[0-9a-f]{64}\.\d+\.\d+\.partial$/;

/**
 * Keeps `bytes`, whose SHA-256 is `fileHash`, then removes the oldest kept
 * exports beyond `KEPT_EXPORTS`. Returns why it could not, or `null`.
 */
export function keepExport(store: Store, fileHash: string, bytes: Buffer): string | null {
  const folder = folderOf(store);
  if (folder === null || !HASH.test(fileHash)) return null;
  if (linked(folder)) return `could not keep the export: ${folder} is a symbolic link`;
  let partial: string | null = null;
  try {
    mkdirSync(folder, { recursive: true });
    // `mkdirSync` follows a link made since the check above.
    if (linked(folder)) return `could not keep the export: ${folder} is a symbolic link`;
    const path = join(folder, fileHash);
    // Another process may keep the same export at once: each writes its own file, then renames.
    partial = `${path}.${process.pid}.${Date.now()}.partial`;
    writeFileSync(partial, bytes, { flag: "wx" });
    renameSync(partial, path);
    partial = null;
    prune(folder, fileHash);
    return null;
  } catch (error) {
    return `could not keep the export: ${(error as Error).message}`;
  } finally {
    if (partial !== null) rmSync(partial, { force: true });
  }
}

/**
 * Removes the oldest kept exports beyond `KEPT_EXPORTS`, never `kept`, and
 * each partial file older than `PARTIAL_AGE_MS`: one a failed or cut-off
 * keep left, never a live writer's.
 */
function prune(folder: string, kept: string): void {
  const files = readdirSync(folder).flatMap((name) => {
    if (!HASH.test(name) && !PARTIAL.test(name)) return [];
    try {
      return [{ name, at: statSync(join(folder, name)).mtimeMs }];
    } catch {
      return [];
    }
  });
  const abandonedBefore = Date.now() - PARTIAL_AGE_MS;
  for (const { name, at } of files) {
    if (PARTIAL.test(name) && at < abandonedBefore) rmSync(join(folder, name), { force: true });
  }
  const exports = files
    .filter(({ name }) => HASH.test(name))
    .sort((a, b) => b.at - a.at || (a.name < b.name ? -1 : 1));
  for (const { name } of exports.slice(KEPT_EXPORTS)) {
    if (name !== kept) rmSync(join(folder, name), { force: true });
  }
}

/** The kept export `fileHash`, when it is kept and whole; else `null`. */
export function keptExport(store: Store, fileHash: string): Buffer | null {
  const folder = readFolderOf(store);
  if (folder === null || !HASH.test(fileHash)) return null;
  let bytes: Buffer;
  try {
    bytes = readFileSync(join(folder, fileHash));
  } catch {
    return null;
  }
  return createHash("sha256").update(bytes).digest("hex") === fileHash ? bytes : null;
}

/** Whether the export `fileHash` is kept, without reading it. */
export function isKept(store: Store, fileHash: string): boolean {
  const folder = readFolderOf(store);
  if (folder === null || !HASH.test(fileHash)) return false;
  try {
    return statSync(join(folder, fileHash)).isFile();
  } catch {
    return false;
  }
}
