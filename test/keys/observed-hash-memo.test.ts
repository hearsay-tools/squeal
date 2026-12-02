import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { createHashCalls, realCreateHash } = vi.hoisted(() => ({
  createHashCalls: { count: 0 },
  realCreateHash: { fn: null as typeof import("node:crypto").createHash | null },
}));

vi.mock("node:crypto", async (importOriginal) => {
  const actual = await importOriginal<typeof import("node:crypto")>();
  realCreateHash.fn = actual.createHash;
  return {
    ...actual,
    createHash: (...args: Parameters<typeof actual.createHash>) => {
      createHashCalls.count++;
      return actual.createHash(...args);
    },
  };
});

import {
  Listings,
  NAMES_HASH_MEMO_LIMIT,
  NAMES_HASH_MEMO_MAX_CHARS,
  NAMES_HASH_MEMO_MAX_ENTRY_CHARS,
  namesHash,
} from "../../src/core/keys/observed.js";

function unmemoizedNamesHash(names: readonly string[]): string {
  const hashFn = realCreateHash.fn;
  if (hashFn === null) throw new Error("expected node:crypto createHash to be captured");
  const sorted = [...names].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  return hashFn("sha1").update(sorted.join("\0")).digest("hex");
}

describe("observed.ts hash memoization (row 025-45)", () => {
  const dirs: string[] = [];

  beforeEach(() => {
    createHashCalls.count = 0;
  });

  afterEach(() => {
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  it("equal input hashed once", () => {
    const first = namesHash(["beta.ts", "alpha.ts", "gamma.ts"]);
    expect(createHashCalls.count).toBe(1);

    // Same names in same order and in different order normalize to the same canonical input.
    const second = namesHash(["beta.ts", "alpha.ts", "gamma.ts"]);
    const third = namesHash(["gamma.ts", "alpha.ts", "beta.ts"]);
    expect(second).toBe(first);
    expect(third).toBe(first);
    expect(createHashCalls.count).toBe(1);
  });

  it("a changed input hashed again", () => {
    const base = namesHash(["a.ts", "b.ts"]);
    expect(createHashCalls.count).toBe(1);

    // Adding an entry invalidates the memo key and hashes again.
    const added = namesHash(["a.ts", "b.ts", "c.ts"]);
    expect(added).not.toBe(base);
    expect(createHashCalls.count).toBe(2);

    // Removing an entry invalidates the memo key and hashes again.
    const removed = namesHash(["a.ts"]);
    expect(removed).not.toBe(base);
    expect(createHashCalls.count).toBe(3);

    // Renaming an entry invalidates the memo key and hashes again.
    const renamed = namesHash(["a.ts", "d.ts"]);
    expect(renamed).not.toBe(base);
    expect(createHashCalls.count).toBe(4);
  });

  it("outputs byte-equal to unmemoized sha1 across namesHash and Listings", () => {
    const samples = [
      ["only.ts"],
      ["z.ts", "a.ts", "m.ts"],
      ["index.ts", "README.md", ".gitignore"],
      ["a-1.ts", "a_1.ts", "A.ts"],
    ];
    for (const names of samples) {
      const expected = unmemoizedNamesHash(names);
      const first = namesHash([...names]);
      const second = namesHash([...names].reverse());
      expect(first).toBe(expected);
      expect(second).toBe(expected);
    }

    const root = mkdtempSync(join(tmpdir(), "squeal-obs-memo-"));
    dirs.push(root);
    mkdirSync(join(root, "src"), { recursive: true });
    writeFileSync(join(root, "src/one.ts"), "export const one = 1;\n");
    writeFileSync(join(root, "src/two.ts"), "export const two = 2;\n");

    const listings = new Listings(() => ["src/one.ts", "src/two.ts"], root);
    expect(listings.hashOf("src")).toBe(unmemoizedNamesHash(["one.ts", "two.ts"]));
    expect(listings.hashOf("src")).toBe(unmemoizedNamesHash(["one.ts", "two.ts"]));
  });

  it("Listings.hashOf and Listings.apply hash repeated equal directory listings once and re-hash on disk changes", () => {
    const root = mkdtempSync(join(tmpdir(), "squeal-obs-listings-"));
    dirs.push(root);
    mkdirSync(join(root, "pkg"), { recursive: true });
    mkdirSync(join(root, "ignored"), { recursive: true });
    writeFileSync(join(root, "pkg/unique-p1.ts"), "1\n");
    writeFileSync(join(root, "pkg/unique-p2.ts"), "2\n");
    writeFileSync(join(root, "ignored/unique-i1.json"), "{}\n");

    const listings = new Listings(() => ["pkg/unique-p1.ts", "pkg/unique-p2.ts"], root);
    const expectedPkg = unmemoizedNamesHash(["unique-p1.ts", "unique-p2.ts"]);
    const expectedIgnored = unmemoizedNamesHash(["unique-i1.json"]);

    createHashCalls.count = 0;
    // 10 repeated hashOf calls + 10 repeated apply calls on unchanged directories:
    // only 2 distinct directory name lists exist, so only 2 hashes should run.
    for (let i = 0; i < 10; i++) {
      expect(listings.hashOf("pkg")).toBe(expectedPkg);
      expect(listings.hashOf("ignored")).toBe(expectedIgnored);
      expect(listings.apply([])).toEqual([]);
    }
    expect(createHashCalls.count).toBe(2);

    // Changing a directory on disk invalidates the input and hashes again.
    writeFileSync(join(root, "ignored/unique-i2.json"), "{}\n");
    expect(listings.apply([])).toEqual(["ignored/"]);
    expect(listings.hashOf("ignored")).toBe(
      unmemoizedNamesHash(["unique-i1.json", "unique-i2.json"]),
    );
    expect(createHashCalls.count).toBe(3);
  });

  it("bounds entry count at NAMES_HASH_MEMO_LIMIT and re-hashes evicted entries with byte-equal output", () => {
    const sentinel = ["bound-sentinel-a.ts", "bound-sentinel-b.ts"];
    const expected = unmemoizedNamesHash(sentinel);
    const first = namesHash([...sentinel]);
    expect(first).toBe(expected);
    expect(namesHash([...sentinel])).toBe(expected);
    const afterSeed = createHashCalls.count;

    // Insert NAMES_HASH_MEMO_LIMIT distinct entries so the memo clears at its cap.
    for (let i = 0; i < NAMES_HASH_MEMO_LIMIT; i++) {
      namesHash([`bound-entry-${i}.ts`]);
    }
    expect(createHashCalls.count).toBe(afterSeed + NAMES_HASH_MEMO_LIMIT);

    // The earlier sentinel was cleared and must hash again, producing the exact same digest.
    const beforeRehash = createHashCalls.count;
    expect(namesHash([...sentinel])).toBe(expected);
    expect(createHashCalls.count).toBe(beforeRehash + 1);
    expect(namesHash([...sentinel])).toBe(expected);
    expect(createHashCalls.count).toBe(beforeRehash + 1);
  });

  it("the memo clears when its character budget is reached", () => {
    const sentinel = ["char-budget-sentinel-a.ts", "char-budget-sentinel-b.ts"];
    const expected = unmemoizedNamesHash(sentinel);
    expect(namesHash([...sentinel])).toBe(expected);
    expect(namesHash([...sentinel])).toBe(expected);
    const afterSeed = createHashCalls.count;

    // Insert far fewer than NAMES_HASH_MEMO_LIMIT entries (about 80 entries of ~15,000 chars each,
    // each under NAMES_HASH_MEMO_MAX_ENTRY_CHARS) so total stored characters pass
    // NAMES_HASH_MEMO_MAX_CHARS while entry count stays well below NAMES_HASH_MEMO_LIMIT.
    const entryLen = Math.min(15_000, NAMES_HASH_MEMO_MAX_ENTRY_CHARS - 100);
    const needed = Math.floor(NAMES_HASH_MEMO_MAX_CHARS / entryLen) + 2;
    expect(needed).toBeLessThan(NAMES_HASH_MEMO_LIMIT);
    const pad = "x".repeat(entryLen - 20);
    for (let i = 0; i < needed; i++) {
      const entry = `cb-${String(i).padStart(4, "0")}-${pad}`;
      expect(entry.length).toBeLessThanOrEqual(NAMES_HASH_MEMO_MAX_ENTRY_CHARS);
      namesHash([entry]);
    }
    expect(createHashCalls.count).toBe(afterSeed + needed);

    // The sentinel was cleared by the character budget and must hash again with byte-equal output.
    const beforeRehash = createHashCalls.count;
    expect(namesHash([...sentinel])).toBe(expected);
    expect(createHashCalls.count).toBe(beforeRehash + 1);
    expect(namesHash([...sentinel])).toBe(expected);
    expect(createHashCalls.count).toBe(beforeRehash + 1);
  });

  it("does not store inputs larger than NAMES_HASH_MEMO_MAX_ENTRY_CHARS and keeps existing entries", () => {
    const small = ["small-retained-entry.ts"];
    const smallHash = namesHash([...small]);
    const afterSmall = createHashCalls.count;

    // Build an input whose joined length exceeds NAMES_HASH_MEMO_MAX_ENTRY_CHARS.
    const huge: string[] = [];
    for (let i = 0; i * 20 <= NAMES_HASH_MEMO_MAX_ENTRY_CHARS + 200; i++) {
      huge.push(`oversized-file-${String(i).padStart(5, "0")}.ts`);
    }
    expect(huge.join("\0").length).toBeGreaterThan(NAMES_HASH_MEMO_MAX_ENTRY_CHARS);
    const expectedHuge = unmemoizedNamesHash(huge);

    // Each call hashes the oversized input rather than storing it, with byte-equal output.
    expect(namesHash([...huge])).toBe(expectedHuge);
    expect(namesHash([...huge])).toBe(expectedHuge);
    expect(createHashCalls.count).toBe(afterSmall + 2);

    // Existing normal entries remain cached.
    expect(namesHash([...small])).toBe(smallHash);
    expect(createHashCalls.count).toBe(afterSmall + 2);
  });
});
