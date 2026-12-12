import { mkdirSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { git, initRepo, tempDir } from "../hash/git-repo.js";

/*
 * Row 018-111: a repository and listing sets on both sides of the command
 * line's limit for `listingMoves` (`listing-moves-many.test.ts`,
 * `listing-moves-linked.test.ts`). Linux only: macOS and Windows refuse a
 * name that is no UTF-8.
 */

export const ODD = "odd-�";

/** `root/<before><ff><after>`, a name no UTF-8 reads. */
function raw(root: string, before: string, after: string): Buffer {
  return Buffer.concat([Buffer.from(`${root}/${before}`), Buffer.from([0xff]), Buffer.from(after)]);
}

/**
 * Tracked: `lib/a.txt`, `lib/gone.txt` (deleted since), `other/c.txt`,
 * `odd-<ff>/deep/file`. Untracked: `lib/new.txt`, the link `lib/link` to
 * `other`, `odd-�/own.txt`, and the link `outside` to `other`. Its
 * removal goes to `cleanups`.
 */
export function listingRepo(cleanups: (() => void)[]): AbsolutePath {
  const { path: root, cleanup } = tempDir("squeal-listing-moves-");
  cleanups.push(cleanup);
  initRepo(root, { "lib/a.txt": "a\n", "lib/gone.txt": "g\n", "other/c.txt": "c\n" });
  mkdirSync(raw(root, "odd-", "/deep"), { recursive: true });
  writeFileSync(raw(root, "odd-", "/deep/file"), "tracked\n");
  git(root, ["add", "--all"]);
  git(root, ["commit", "-qm", "bytes"]);
  unlinkSync(join(root, "lib/gone.txt"));
  writeFileSync(join(root, "lib/new.txt"), "n\n");
  symlinkSync("../other", join(root, "lib/link"));
  mkdirSync(join(root, ODD));
  writeFileSync(join(root, ODD, "own.txt"), "untracked\n");
  symlinkSync("other", join(root, "outside"));
  return root as AbsolutePath;
}

/** `count` listings below which nothing lies, the last `width` bytes long (or every one, `all`). */
function missing(count: number, width = 10, all = false): RelativePath[] {
  const long = (i: number) => `m/${"w".repeat(width - 3 - String(i).length)}${i}/`;
  return Array.from({ length: count }, (_, i) => (all || i === count - 1 ? long(i) : `m/${i}/`));
}

/** The listings of the repository's files. */
export const REAL: RelativePath[] = ["lib/", `${ODD}/`, `${ODD}/deep/`, "other/"];

/** `REAL` among 100 and 101 listings, 50 just under and over 16 KiB of pathspecs, and 2.4 MB. */
export function listingSizes(): Record<string, RelativePath[]> {
  const under = [...REAL, ...missing(50 - REAL.length, 300)];
  const bytes = under.reduce(
    (sum, listing) => sum + Buffer.byteLength(listing.slice(0, -1)) + 1,
    0,
  );
  const padded = (extra: number) => [...REAL, ...missing(50 - REAL.length, 300 + extra)];
  return {
    "100 listings": [...REAL, ...missing(100 - REAL.length)],
    "101 listings": [...REAL, ...missing(101 - REAL.length)],
    "16 KiB": padded(16 * 1024 - bytes),
    "16 KiB + 1": padded(16 * 1024 - bytes + 1),
    // 2.4 MB of pathspecs: past Linux's command line (`spawn E2BIG` before the row).
    "24,000 listings": [...REAL, ...missing(24_000, 100, true)],
  };
}
