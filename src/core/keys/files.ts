import { statSync } from "node:fs";
import { readdir, readFile, stat } from "node:fs/promises";
import { sep } from "node:path";
import { compare } from "../fs/compare.js";
import { isMissing } from "../fs/errors.js";
import type { AbsolutePath } from "../types/common.js";

/** The bytes of the file at `path`, or `null` when it is missing or not a file. */
export async function readIfFile(path: AbsolutePath): Promise<Buffer | null> {
  try {
    if (!(await stat(path)).isFile()) return null;
    return await readFile(path);
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}

/**
 * Whether `path` is a file by `readIfFile`'s test, read at once: a directory,
 * like a missing path, is not one, so it enters no key (row 011-487, review
 * 011-487-0.1.756 B1).
 */
export function isFileSync(path: AbsolutePath): boolean {
  try {
    return statSync(path).isFile();
  } catch (error) {
    if (isMissing(error)) return false;
    throw error;
  }
}

/** Entries below `dir`, relative to it with `/` separators, sorted. Empty when `dir` is missing. */
export async function listEntries(dir: AbsolutePath): Promise<string[]> {
  try {
    const entries = await readdir(dir, { recursive: true });
    return entries.map((entry) => entry.split(sep).join("/")).sort(compare);
  } catch (error) {
    if (isMissing(error)) return [];
    throw error;
  }
}
