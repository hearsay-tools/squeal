import { createHash } from "node:crypto";
import {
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
 * store holds no import's end of life, so the newest `KEPT_EXPORTS` files
 * stay and older ones go when a newer one is kept; a worktree whose
 * export went fetches it again, as before this row.
 */

/** How many exports stay kept: one per main commit worktrees start from (about 8.3 MB each for Squawk). */
export const KEPT_EXPORTS = 8;

/** The folder of kept exports; `null` for a store without paths (a test's fake). */
function folderOf(store: Store): string | null {
  const paths = storePathsOf(store);
  return paths === null ? null : join(paths.dir, "exports");
}

const HASH = /^[0-9a-f]{64}$/;

/**
 * Keeps `bytes`, whose SHA-256 is `fileHash`, then removes the oldest kept
 * exports beyond `KEPT_EXPORTS`. Returns why it could not, or `null`.
 */
export function keepExport(store: Store, fileHash: string, bytes: Buffer): string | null {
  const folder = folderOf(store);
  if (folder === null || !HASH.test(fileHash)) return null;
  try {
    mkdirSync(folder, { recursive: true });
    const path = join(folder, fileHash);
    // Another process may keep the same export at once: each writes its own file, then renames.
    const partial = `${path}.${process.pid}.${Date.now()}.partial`;
    writeFileSync(partial, bytes);
    renameSync(partial, path);
    prune(folder, fileHash);
    return null;
  } catch (error) {
    return `could not keep the export: ${(error as Error).message}`;
  }
}

/** Removes the oldest kept exports beyond `KEPT_EXPORTS`, never `kept`. */
function prune(folder: string, kept: string): void {
  const files = readdirSync(folder)
    .filter((name) => HASH.test(name))
    .flatMap((name) => {
      try {
        return [{ name, at: statSync(join(folder, name)).mtimeMs }];
      } catch {
        return [];
      }
    })
    .sort((a, b) => b.at - a.at || (a.name < b.name ? -1 : 1));
  for (const { name } of files.slice(KEPT_EXPORTS)) {
    if (name !== kept) rmSync(join(folder, name), { force: true });
  }
}

/** The kept export `fileHash`, when it is kept and whole; else `null`. */
export function keptExport(store: Store, fileHash: string): Buffer | null {
  const folder = folderOf(store);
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
  const folder = folderOf(store);
  if (folder === null || !HASH.test(fileHash)) return false;
  try {
    return statSync(join(folder, fileHash)).isFile();
  } catch {
    return false;
  }
}
