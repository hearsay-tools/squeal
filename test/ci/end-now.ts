import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { type EndRead, signatureOf } from "../../src/core/ci/certify.js";
import { blobHash } from "../../src/core/hash/blob.js";

/**
 * Each path's end read in `root` now, in this process (`EndState.end`): a
 * test's stand-in for `ci record`'s end reads (`endReads`), which run in a
 * child. `null` for a path that is gone or no regular file.
 */
export function endNow(root: string): (path: string) => EndRead | null {
  return (path) => {
    const abs = join(root, path);
    try {
      const stat = lstatSync(abs);
      if (!stat.isFile()) return null;
      return { hash: blobHash(readFileSync(abs), "sha1"), signature: signatureOf(stat) };
    } catch {
      return null;
    }
  };
}
