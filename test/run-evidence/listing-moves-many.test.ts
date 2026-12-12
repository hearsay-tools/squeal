import { afterEach, describe, expect, it } from "vitest";
import { fitsPathspecs } from "../../src/core/fs/git-names.js";
import { listingMoves } from "../../src/core/run-evidence/listings.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { listingRepo, listingSizes, ODD, REAL } from "./listing-moves-fixture.js";

/*
 * Row 018-111: `listingMoves` (the `squeal code` keeper's listings) passed
 * every listing directory to three `git ls-files` calls. Past
 * `fitsPathspecs` git lists the whole worktree, and a name is kept by its
 * bytes below a listing's (review 0.1.804 B1). The answer is the same with
 * a few listings as with more than one command line holds.
 * `listing-moves-linked.test.ts` checks what reaches `linkedFiles`.
 * Linux only: macOS and Windows refuse a name that is no UTF-8.
 */

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

const directories = (listings: readonly RelativePath[]) =>
  listings.map((listing) => listing.slice(0, -1));

describe.skipIf(process.platform !== "linux")(
  "listingMoves past one command line (row 018-111)",
  () => {
    it("asks with listings on both sides of the command line's limit", () => {
      expect(
        Object.entries(listingSizes()).map(([size, listings]) => [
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
      const root = listingRepo(cleanups);
      // Before the run: what the keys held, `odd-�/own.txt` among them, `lib/new.txt` not.
      const before = new Set<RelativePath>([
        "lib/a.txt",
        "lib/gone.txt",
        `${ODD}/own.txt`,
        "other/c.txt",
      ]);
      const moved = async (listings: readonly RelativePath[]) =>
        (await listingMoves(root, before, new Set(listings), () => [])).sort();
      // `lib/` lost `gone.txt` and gained `new.txt` and the files below `lib/link`. Decoded
      // first, the tracked `odd-<ff>/deep/file` would read as below `odd-�/` and move it.
      expect(await moved(REAL)).toEqual(["lib/"]);
      for (const [size, listings] of Object.entries(listingSizes())) {
        expect({ size, moved: await moved(listings) }).toEqual({ size, moved: ["lib/"] });
      }
    });

    it("moves a listing a decoded name would hide, at every size", async () => {
      const root = listingRepo(cleanups);
      // Without `odd-�/own.txt` before, its listing moved: the untracked file came.
      const before = new Set<RelativePath>(["lib/a.txt", "lib/gone.txt", "other/c.txt"]);
      for (const [size, listings] of Object.entries({ few: REAL, ...listingSizes() })) {
        const moved = (await listingMoves(root, before, new Set(listings), () => [])).sort();
        expect({ size, moved }).toEqual({ size, moved: ["lib/", `${ODD}/`] });
      }
    });
  },
);
