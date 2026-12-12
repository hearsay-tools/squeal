import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { inputsOfReadsHere, listingsBelowHere } from "../../src/core/ci/inputs.js";
import { fitsPathspecs } from "../../src/core/fs/git-names.js";
import { git, initRepo, tempDir } from "../hash/git-repo.js";

/*
 * Review 0.1.804 B1 (row 018-108): past `fitsPathspecs` git lists without
 * pathspecs, and a name holding a byte no UTF-8 reads (`bad-<ff>.txt`)
 * decoded first passed for an untracked `bad-�.txt`, so one path's
 * answer depended on how many others were asked. Names are kept by their
 * bytes: the answer is the scoped query's at 100 and 101 paths, on both
 * sides of 16 KiB, and one observation's inputs do not move with another's.
 * Linux only: macOS and Windows refuse a name that is no UTF-8.
 */

const SCRATCH = "bad-�.txt";
const ODD = "odd-�";

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

/** `root/<before><ff><after>`, a name no UTF-8 reads. */
function raw(root: string, before: string, after: string): Buffer {
  return Buffer.concat([Buffer.from(`${root}/${before}`), Buffer.from([0xff]), Buffer.from(after)]);
}

/**
 * Tracked: `bad-<ff>.txt`, `odd-<ff>/deep/file`, `fixtures/<ff>/x.txt` and
 * `data/x.txt`. Untracked beside them: `bad-�.txt` and `odd-�/own.txt`.
 */
function repo(): string {
  const { path: root, cleanup } = tempDir("squeal-byte-names-");
  cleanups.push(cleanup);
  initRepo(root, { "data/x.txt": "x\n" });
  writeFileSync(raw(root, "bad-", ".txt"), "tracked\n");
  mkdirSync(raw(root, "odd-", "/deep"), { recursive: true });
  writeFileSync(raw(root, "odd-", "/deep/file"), "tracked\n");
  mkdirSync(raw(root, "fixtures/", ""), { recursive: true });
  writeFileSync(raw(root, "fixtures/", "/x.txt"), "tracked\n");
  git(root, ["add", "--all"]);
  git(root, ["commit", "-qm", "bytes"]);
  writeFileSync(join(root, SCRATCH), "untracked scratch\n");
  mkdirSync(join(root, ODD));
  writeFileSync(join(root, ODD, "own.txt"), "untracked\n");
  return root;
}

/** `count` paths, none of them a file, the first `count - 1` short and the last `width` bytes long. */
function missing(count: number, width = 10): string[] {
  return Array.from({ length: count }, (_, i) =>
    i === count - 1 ? `m/${"w".repeat(width - 2 - String(i).length)}${i}` : `m/${i}`,
  );
}

/** Asked lists of 100 and 101 unique paths, and of 50 paths just under and over 16 KiB. */
function sizes(first: readonly string[]): Record<string, string[]> {
  const under = [...first, ...missing(50 - first.length, 300)];
  const bytes = under.reduce((sum, path) => sum + Buffer.byteLength(path) + 1, 0);
  const padded = (extra: number) => [...first, ...missing(50 - first.length, 300 + extra)];
  return {
    "100 paths": [...first, ...missing(100 - first.length)],
    "101 paths": [...first, ...missing(101 - first.length)],
    "16 KiB": padded(16 * 1024 - bytes),
    "16 KiB + 1": padded(16 * 1024 - bytes + 1),
  };
}

describe.skipIf(process.platform !== "linux")("names that are no UTF-8 (review 0.1.804 B1)", () => {
  it("asks with paths on both sides of the command line's limit", () => {
    const asked = sizes(["x"]);
    expect(
      [asked["100 paths"], asked["16 KiB"]].map((paths) => fitsPathspecs(paths ?? [])),
    ).toEqual([true, true]);
    expect(
      [asked["101 paths"], asked["16 KiB + 1"]].map((paths) => fitsPathspecs(paths ?? [])),
    ).toEqual([false, false]);
  });

  it("keys the tracked rewritten files of the scoped query, never a scratch file a byte name decodes to", async () => {
    const root = repo();
    for (const [size, rewritten] of Object.entries(sizes([SCRATCH, "data/x.txt"]))) {
      const inputs = await inputsOfReadsHere(root, [
        { closure: new Set(), observed: { paths: [], directories: [], rewritten } },
      ]);
      expect(inputs, size).toEqual([["data/x.txt"]]);
    }
  });

  it("keeps one observation's inputs when another pushes the paths asked past the limit", async () => {
    const root = repo();
    const own = { paths: [], directories: [], rewritten: [SCRATCH, "data/x.txt"] };
    const alone = await inputsOfReadsHere(root, [{ closure: new Set(), observed: own }]);
    const beside = await inputsOfReadsHere(root, [
      { closure: new Set(), observed: own },
      { closure: new Set(), observed: { paths: [], directories: [], rewritten: missing(200) } },
    ]);
    expect(alone).toEqual([["data/x.txt"]]);
    expect(beside).toEqual([["data/x.txt"], []]);
  });

  it("lists the directories below a recursive listing as the scoped query does, a byte name below it kept", async () => {
    const root = repo();
    for (const [size, asked] of Object.entries(sizes([ODD, "fixtures"]))) {
      const below = await listingsBelowHere(root, asked);
      expect(below(ODD), size).toEqual([`${ODD}/`]);
      // A name no UTF-8 reads, below a directory asked, is listed, decoded as git's text reads it.
      expect(below("fixtures"), size).toEqual(["fixtures/", "fixtures/�/"]);
    }
  });
});
