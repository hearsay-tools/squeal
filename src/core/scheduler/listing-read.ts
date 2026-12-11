import { createHash } from "node:crypto";
import {
  type BigIntStats,
  lstatSync,
  readdirSync,
  realpathSync,
  type Stats,
  statSync,
} from "node:fs";
import { join } from "node:path";
import type { AbsolutePath, RelativePath } from "../types/common.js";

/*
 * Row 025-58: how a start reads a directory a listing names or resolves
 * through (`StartListings.check`, `listing-view.ts`). Nothing here names a
 * repository, runner or path.
 */

/** A listed directory as one read finds it: its stat identity and its view, both or neither stable. */
export interface ListingRead {
  /** `mtime/ctime/inode` in nanoseconds of what stands at the path, `-` when nothing does. */
  readonly identity: string;
  /** `listingView`; `undefined` where it declines or the directory moved during the read. */
  readonly view: string | undefined;
  /** Its mtime in milliseconds; `undefined` when nothing stands there, `Infinity` (racy) when it moved during the read. */
  readonly mtimeMs: number | undefined;
}

/** Reads `directory` under `root`: its identity before and after its view, which must agree. */
export function readListing(root: AbsolutePath, directory: RelativePath): ListingRead {
  const before = identityOf(root, directory);
  const view = listingView(root, directory);
  const after = identityOf(root, directory);
  const stable = before.identity === after.identity;
  return {
    identity: after.identity,
    view: stable ? view : undefined,
    mtimeMs: stable ? after.mtimeMs : Number.POSITIVE_INFINITY,
  };
}

/** Reads a component's identity only: a directory a listing resolves through, whose view no walk reads. */
export function readComponent(root: AbsolutePath, directory: RelativePath): ListingRead {
  const { identity, mtimeMs } = identityOf(root, directory);
  return { identity, view: undefined, mtimeMs };
}

/**
 * What stands at `directory` under `root`, not following a symlink there
 * (a symlink's own identity); the root itself is followed, since every walk
 * reads through it.
 */
function identityOf(
  root: AbsolutePath,
  directory: RelativePath,
): { identity: string; mtimeMs: number | undefined } {
  let stats: BigIntStats | undefined;
  try {
    stats =
      directory === ""
        ? statSync(root, { bigint: true, throwIfNoEntry: false })
        : lstatSync(join(root, directory), { bigint: true, throwIfNoEntry: false });
  } catch {
    stats = undefined;
  }
  if (stats === undefined) return { identity: "-", mtimeMs: undefined };
  return {
    identity: `${stats.mtimeNs}/${stats.ctimeNs}/${stats.ino}`,
    mtimeMs: Number(stats.mtimeNs / 1_000_000n),
  };
}

/**
 * Row 025-58 (redo, reviews 025-w17 B2, 025-w17-r2 B2 and B3): what a walk
 * of the listed `directory` under `root` could read, hashed: its own kind
 * and, for a directory, each entry's name with its kind, as one
 * `JSON.stringify` (names as hex of their bytes), so no name can stand for a
 * delimiter. `undefined` where it could not prove that: a symlink at or above
 * it under `root` or among its entries, a path that escapes `root`, a read
 * error. Nothing here names a repository, runner or path.
 */
export function listingView(root: AbsolutePath, directory: RelativePath): string | undefined {
  const parts = directory === "" ? [] : directory.split("/");
  if (parts.some((part) => part === "" || part === "." || part === "..")) return undefined;
  try {
    const own = ownKind(root, parts);
    if (own === undefined) return undefined;
    const seen: unknown[] = [own];
    if (own === "d") {
      const entries = readdirSync(join(root, directory), {
        withFileTypes: true,
        encoding: "buffer",
      });
      // Every component counts, after the read too: the real path is the path itself under the root.
      if (realpathSync(join(root, directory)) !== join(realpathSync(root), directory)) {
        return undefined;
      }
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
