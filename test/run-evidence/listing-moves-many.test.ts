import { mkdirSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fitsPathspecs } from "../../src/core/fs/git-names.js";
import { listingMoves } from "../../src/core/run-evidence/listings.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { git, initRepo, tempDir } from "../hash/git-repo.js";

/*
 * Row 018-111: `listingMoves` (the `squeal code` keeper's listings) passed
 * every listing directory to three `git ls-files` calls. Past
 * `fitsPathspecs` git lists the whole worktree, and a name is kept by its
 * bytes below a listing's (review 0.1.804 B1). The answer is the same with
 * a few listings as with more than one command line holds, and an untracked
 * path outside the listings never reaches `linkedFiles`.
 * Linux only: macOS and Windows refuse a name that is no UTF-8.
 */

const linked = vi.hoisted(() => ({ asked: [] as string[] }));
vi.mock("../../src/core/watcher/linked-files.js", async (original) => {
  const real = await original<typeof import("../../src/core/watcher/linked-files.js")>();
  return {
    ...real,
    linkedFiles: (root: AbsolutePath, paths: readonly RelativePath[], extra?: RelativePath[]) => {
      linked.asked.push(...paths);
      return real.linkedFiles(root, paths, extra);
    },
  };
});

const ODD = "odd-�";

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  linked.asked = [];
});

/** `root/<before><ff><after>`, a name no UTF-8 reads. */
function raw(root: string, before: string, after: string): Buffer {
  return Buffer.concat([Buffer.from(`${root}/${before}`), Buffer.from([0xff]), Buffer.from(after)]);
}

/**
 * Tracked: `lib/a.txt`, `lib/gone.txt` (deleted since), `other/c.txt`,
 * `odd-<ff>/deep/file`. Untracked: `lib/new.txt`, the link `lib/link` to
 * `other`, `odd-�/own.txt`, and the link `outside` to `other`.
 */
function repo(): AbsolutePath {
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

const REAL: RelativePath[] = ["lib/", `${ODD}/`, `${ODD}/deep/`, "other/"];

/** Listings of 100 and 101 directories, and of 50 just under and over 16 KiB of pathspecs. */
function sizes(): Record<string, RelativePath[]> {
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

const directories = (listings: readonly RelativePath[]) =>
  listings.map((listing) => listing.slice(0, -1));

describe.skipIf(process.platform !== "linux")(
  "listingMoves past one command line (row 018-111)",
  () => {
    it("asks with listings on both sides of the command line's limit", () => {
      const asked = sizes();
      expect(
        Object.entries(asked).map(([size, listings]) => [
          size,
          fitsPathspecs(directories(listings)),
        ]),
      ).toEqual([
        ["100 listings", true],
        ["101 listings", false],
        ["16 KiB", true],
        ["16 KiB + 1", false],
        ["24,000 listings", false],
      ]);
    });

    it("moves the same listings with a few listings as with more than one command line holds", async () => {
      const root = repo();
      // Before the run: what the keys held, `odd-�/own.txt` among them, `lib/new.txt` not.
      const before = new Set<RelativePath>([
        "lib/a.txt",
        "lib/gone.txt",
        `${ODD}/own.txt`,
        "other/c.txt",
      ]);
      const answer = async (listings: readonly RelativePath[]) => {
        linked.asked = [];
        const moved = (await listingMoves(root, before, new Set(listings), () => [])).sort();
        return { moved, linked: [...linked.asked].sort() };
      };
      const few = await answer(REAL);
      // `lib/` lost `gone.txt` and gained `new.txt` and the files below `lib/link`. Decoded
      // first, the tracked `odd-<ff>/deep/file` would read as below `odd-�/` and move it.
      expect(few.moved).toEqual(["lib/"]);
      expect(few.linked).toEqual(["lib/link", "lib/new.txt", `${ODD}/own.txt`]);
      for (const [size, listings] of Object.entries(sizes())) {
        expect({ size, ...(await answer(listings)) }).toEqual({ size, ...few });
      }
    });

    it("moves a listing a decoded name would hide, at every size", async () => {
      const root = repo();
      // Without `odd-�/own.txt` before, its listing moved: the untracked file came.
      const before = new Set<RelativePath>(["lib/a.txt", "lib/gone.txt", "other/c.txt"]);
      for (const [size, listings] of Object.entries({ few: REAL, ...sizes() })) {
        const moved = (await listingMoves(root, before, new Set(listings), () => [])).sort();
        expect({ size, moved }).toEqual({ size, moved: ["lib/", `${ODD}/`] });
      }
    });
  },
);
