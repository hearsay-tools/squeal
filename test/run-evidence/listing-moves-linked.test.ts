import { afterEach, describe, expect, it, vi } from "vitest";
import { listingMoves } from "../../src/core/run-evidence/listings.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { listingRepo, listingSizes, ODD, REAL } from "./listing-moves-fixture.js";

/*
 * Row 018-111: past `fitsPathspecs`, `listingMoves` lists the whole
 * worktree. An untracked path outside the listings (the link `outside`)
 * must not reach `linkedFiles`, which walks every symlinked directory it is
 * given: the paths it gets are the ones a few listings give it. In the
 * `unit-isolated` project (`MOCKED` in `vitest.config.ts`): it replaces
 * `linkedFiles` with a recording wrapper.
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

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

describe.skipIf(process.platform !== "linux")("listingMoves and linkedFiles (row 018-111)", () => {
  it("gives linkedFiles the untracked paths below the listings only, at every size", async () => {
    const root = listingRepo(cleanups);
    const before = new Set<RelativePath>(["lib/a.txt", "lib/gone.txt", "other/c.txt"]);
    for (const [size, listings] of Object.entries({ few: REAL, ...listingSizes() })) {
      linked.asked = [];
      await listingMoves(root, before, new Set(listings), () => []);
      expect({ size, linked: [...linked.asked].sort() }).toEqual({
        size,
        linked: ["lib/link", "lib/new.txt", `${ODD}/own.txt`],
      });
    }
  });
});
