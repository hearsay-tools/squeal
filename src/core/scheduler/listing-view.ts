import { createHash } from "node:crypto";
import { lstatSync, readdirSync, realpathSync, type Stats } from "node:fs";
import { join } from "node:path";
import type { AbsolutePath, RelativePath } from "../types/common.js";

/**
 * Row 025-58: what a walk of the listed `directory` under `root` could read,
 * read at each call, hashed: its own kind and, for a directory, each entry's
 * name with its kind, as one `JSON.stringify` (names as hex of their bytes),
 * so no name can stand for a delimiter (review 025-w17-r2 B3). `undefined`
 * where it could not prove that: a symlink at or above it under `root`
 * (review 025-w17-r2 B2) or among its entries, a path that escapes `root`,
 * a read error. Nothing here names a repository, runner or path.
 */
export function listingViews(root: AbsolutePath): (directory: RelativePath) => string | undefined {
  let real: string | undefined;
  return (directory) => {
    const parts = directory === "" ? [] : directory.split("/");
    if (parts.some((part) => part === "" || part === "." || part === "..")) return undefined;
    try {
      real ??= realpathSync(root);
      const own = ownKind(root, parts);
      if (own === undefined) return undefined;
      const seen: unknown[] = [own];
      if (own === "d") {
        const entries = readdirSync(join(root, directory), {
          withFileTypes: true,
          encoding: "buffer",
        });
        // Every component counts, after the read too: the real path is the path itself under the root.
        if (realpathSync(join(root, directory)) !== join(real, directory)) return undefined;
        const named: [string, string][] = [];
        for (const entry of entries) {
          if (entry.isSymbolicLink()) return undefined;
          named.push([entry.name.toString("hex"), kindOf(entry)]);
        }
        seen.push(named.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
      }
      return createHash("sha256").update(JSON.stringify(seen)).digest("base64");
    } catch {
      return undefined;
    }
  };
}

/**
 * The kind of `parts` under `root`, read one component at a time without
 * following a symlink: `d`, `f`, `o`, or `-` where a component is missing or
 * a file stands where a directory would; `undefined` at any symlink.
 */
function ownKind(root: AbsolutePath, parts: readonly string[]): string | undefined {
  let path: string = root;
  for (const [at, part] of parts.entries()) {
    path = join(path, part);
    const stats = lstatSync(path, { throwIfNoEntry: false });
    if (stats === undefined) return "-";
    if (stats.isSymbolicLink()) return undefined;
    if (at < parts.length - 1 && !stats.isDirectory()) return "-";
    if (at === parts.length - 1) return kindOf(stats);
  }
  return "d";
}

/** `f` a file, `d` a directory, `o` anything else that is no symlink. */
function kindOf(entry: Pick<Stats, "isFile" | "isDirectory">): string {
  return entry.isFile() ? "f" : entry.isDirectory() ? "d" : "o";
}
