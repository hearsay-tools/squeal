import { createHash } from "node:crypto";
import { describe, expect, it } from "vitest";
import type { CandidatePath } from "../../src/core/types/watcher.js";
import { candidatesDigest } from "../../src/core/watcher/change-feed.js";

/*
 * Row 025-55 (spec 025 D18): a full pass keeps the digest of its candidate paths, not their
 * text, and calls two passes the same exactly when the text the feed kept before was equal.
 */

const stat = (mtimeMs: number) => ({ mtimeMs, ctimeMs: mtimeMs, size: 3, inode: 7 });
const candidates = (...items: [string, number | null][]): CandidatePath[] =>
  items.map(([path, at]) => ({ path, stat: at === null ? null : stat(at) }));

/** The text the feed kept before row 025-55. */
const oldKey = (paths: readonly CandidatePath[]) =>
  JSON.stringify(paths.map(({ path, stat }) => [path, stat]));

describe("a full pass's candidate digest", () => {
  it("is the SHA-1 of the text the feed kept before", () => {
    for (const list of [
      candidates(),
      candidates(["a.ts", 1]),
      candidates(["a.ts", 1], ["b/c.ts", null], ['q"uote\\.ts', 2.5]),
    ]) {
      expect(candidatesDigest(list)).toBe(createHash("sha1").update(oldKey(list)).digest("hex"));
    }
  });

  it("is equal for the same paths and stats, and differs for a changed stat, path or order", () => {
    const one = candidates(["a.ts", 1], ["b.ts", 2]);
    expect(candidatesDigest(one)).toBe(candidatesDigest(candidates(["a.ts", 1], ["b.ts", 2])));
    for (const other of [
      candidates(["a.ts", 1], ["b.ts", 3]),
      candidates(["a.ts", 1], ["b.ts", null]),
      candidates(["a.ts", 1], ["c.ts", 2]),
      candidates(["b.ts", 2], ["a.ts", 1]),
      candidates(["a.ts", 1]),
      // One path whose name holds what a split would read as two.
      candidates(['a.ts",{"mtimeMs":1,"ctimeMs":1,"size":3,"inode":7}],["b.ts', 2]),
    ]) {
      expect(candidatesDigest(other)).not.toBe(candidatesDigest(one));
    }
  });
});
