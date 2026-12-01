import type { Dirent } from "node:fs";
import { readdir } from "node:fs/promises";
import { isMissing } from "../fs/errors.js";
import { toAbsolute } from "../fs/paths.js";
import type { RelativePath } from "../types/common.js";
import type { CandidateContext } from "./candidates.js";
import type { NestedRepoMemo, StatChunks } from "./stat-chunks.js";

/**
 * Files and symlinks under `dir`, skipping `.git`, excluded paths and nested repositories.
 * Mirrors `walkFiles` in `candidates.ts` (which stays untouched for the key path) while sharing
 * the pass/batch `NestedRepoMemo` and `StatChunks` budget, fallback and stop check.
 */
export async function walkFilesChunked(
  ctx: CandidateContext,
  chunks: StatChunks,
  nested: NestedRepoMemo,
  dir: RelativePath,
): Promise<RelativePath[] | null> {
  const files: RelativePath[] = [];
  const pending = [dir];
  for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
    if (chunks.stopped) return null;
    let entries: Dirent[];
    try {
      entries = await readdir(toAbsolute(ctx.root, next), { withFileTypes: true });
    } catch (error) {
      if (isMissing(error)) continue;
      throw error;
    }
    if (chunks.stopped) return null;
    chunks.resetChunk();
    for (const entry of entries) {
      if (entry.name === ".git") continue;
      const rel = `${next}/${entry.name}`;
      if (ctx.exclusions.excludes(toAbsolute(ctx.root, rel))) continue;
      if (entry.isDirectory()) {
        let inside = nested.tryIsInsideSync(rel);
        if (inside === null) {
          inside = await nested.isInsideAsync(rel);
          if (inside === null) return null;
        }
        if (!inside) pending.push(rel);
      } else {
        files.push(rel);
      }
    }
  }
  return files;
}

/** Walks every observed linked directory using the pass's shared `NestedRepoMemo` and `StatChunks`. */
export async function filesUnderLinksChunked(
  ctx: CandidateContext,
  chunks: StatChunks,
  nested: NestedRepoMemo,
  linkedDirs: Iterable<RelativePath>,
): Promise<RelativePath[] | null> {
  const files: RelativePath[] = [];
  for (const link of linkedDirs) {
    if (chunks.stopped) return null;
    const walked = await walkFilesChunked(ctx, chunks, nested, link);
    if (walked === null) return null;
    files.push(...walked);
  }
  return files;
}
