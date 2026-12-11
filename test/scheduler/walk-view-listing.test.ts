import { createHash } from "node:crypto";
import { chmodSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { Listings } from "../../src/core/keys/observed.js";
import { listingView } from "../../src/core/scheduler/listing-read.js";
import type { ListingViews } from "../../src/core/scheduler/listing-view.js";
import { listTrust, NO_WRITER_WALK } from "../../src/core/scheduler/proven-walks.js";
import { walkViews } from "../../src/core/scheduler/walk-view.js";
import { writeOwnWalks } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";

/*
 * Row 025-58 (spec 025 D21): the own-walk view (`walk-view.ts`) reads a
 * listing path from the start's snapshot (`StartListings`), whose reader is
 * `listingView`, so a list naming a directory the stat cache never lists has
 * a view and this worktree's unchanged walk proves it. Here the snapshot
 * stands in as a live read (`liveListings`), so each case states what the
 * reader tells apart; `listing-snapshot.test.ts` states when it reads. Read
 * through `listTrust`, a stat cache and an index standing in for the keys,
 * as `own-walk-rule.test.ts` does. `data/` is any directory.
 */

/** The reader the snapshot records, read at each call. */
function liveListings(root: string): ListingViews {
  return { viewOf: (directory) => listingView(root as AbsolutePath, directory), name: () => {} };
}

const REF = { project: "p", path: "test/t.test.ts" } as TestFileRef;
const DIR = "data";
/** An absent path, so row 011-487's rule leaves the list unproven, and a listing path. */
const LIST = [`${DIR}/`, "src/gone.ts", "test/t.test.ts"] as RelativePath[];
const K = "k-walk" as CheckKey;

function setUp() {
  const repo = createRepo();
  mkdirSync(join(repo.main, DIR), { recursive: true });
  for (const name of ["one.txt", "two.txt"]) writeFileSync(join(repo.main, DIR, name), "x\n");
  const store = openRepoStore(repo.commonDir);
  store.worktrees.upsert({
    id: "A" as never,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 0 as never,
    daemon: null,
  });
  const hashes = new Map<string, string | null>([["test/t.test.ts", "h-t"]]);
  const keys = {
    installedOf: () => "fp-1",
    cache: { hashOf: (path: RelativePath) => hashes.get(path) },
    index: { environment: () => "env-1", key: () => null },
    listingViews: liveListings(repo.main),
    startTouched: new Set(),
  };
  const context = { store, root: repo.main, keys, worktreeId: "A" } as never;
  store.testFiles.put({
    testFile: REF,
    closure: assembleClosure({ testFile: REF, paths: LIST }, []),
    updatedAt: 1 as never,
    updatedBy: "A" as never,
  });
  const view = () => walkViews(context)(REF, LIST);
  const record = (recorded = view() as string) =>
    store.transaction(() =>
      writeOwnWalks(
        connectionOf(store),
        "A",
        [{ testFile: REF, key: K, view: recorded }],
        [],
        2 as never,
      ),
    );
  const trust = () => listTrust(context)(REF, store.testFiles.get(REF)?.closure.paths ?? []);
  const at = (name: string) => join(repo.main, DIR, name);
  return { root: repo.main, view, record, trust, at };
}

describe("a list naming a directory the stat cache has not listed (row 025-58)", () => {
  it("has a view, and its recorded walk proves it", () => {
    const { view, record, trust } = setUp();
    expect(trust(), "a list naming an absent path, no writing walk").toBe(NO_WRITER_WALK);
    expect(view(), "the cache holds no listing path; the snapshot lists it").toBeDefined();
    record();
    expect(trust()).toBeNull();
  });

  it("a record of `cand/025-58r3`'s `/6` views proves nothing (review 025-58-r3 B1)", () => {
    const { root, record, trust } = setUp();
    // The same walk as `/6` encoded it: environment, fingerprint, then each path.
    const v6 = createHash("sha256").update("squeal-walk-view/6\0env-1\0fp-1\0");
    v6.update(`${DIR}/\0${listingView(root as AbsolutePath, DIR as RelativePath)}\n`);
    v6.update("src/gone.ts\0-\ntest/t.test.ts\0h-t\n");
    record(v6.digest("base64"));
    expect(trust(), "a /6 record").toBe(NO_WRITER_WALK);
    record();
    expect(trust(), "control: the same walk recorded now").toBeNull();
  });

  it("adding or removing an entry moves the view; restoring the names proves it again", () => {
    const { record, trust, at } = setUp();
    record();
    writeFileSync(at("three.txt"), "x\n");
    expect(trust(), "an entry added").toBe(NO_WRITER_WALK);
    rmSync(at("three.txt"));
    expect(trust(), "the names the walk read").toBeNull();
    rmSync(at("two.txt"));
    expect(trust(), "an entry removed").toBe(NO_WRITER_WALK);
    // A directory added below holds a name too.
    writeFileSync(at("two.txt"), "x\n");
    mkdirSync(at("sub"));
    expect(trust(), "a directory added").toBe(NO_WRITER_WALK);
  });

  it("an entry's bytes are no part of the listing; its names are", () => {
    const { record, trust, at } = setUp();
    record();
    writeFileSync(at("one.txt"), "edited\n");
    expect(trust(), "a listing holds names, as the key's does").toBeNull();
  });

  it("absent, empty and a file at its path are three views; the key lists a file as absent", () => {
    const { root, view, record, trust } = setUp();
    const keyHash = () => new Listings(() => [], root as AbsolutePath).hashOf(DIR as RelativePath);
    const present = keyHash();
    record();
    rmSync(join(root, DIR), { recursive: true });
    const absent = view();
    const absentKey = keyHash();
    expect(absent, "absent: a view, never no view").toBeDefined();
    expect(trust(), "the directory removed").toBe(NO_WRITER_WALK);
    writeFileSync(join(root, DIR), "a file\n");
    const file = view();
    expect(file, "a file at the path: its kind, review 025-w17 B2").toBeDefined();
    expect(file).not.toBe(absent);
    expect(keyHash(), "the key lists it as absent").toBe(absentKey);
    expect(absentKey).not.toBe(present);
    rmSync(join(root, DIR));
    mkdirSync(join(root, DIR));
    expect(view(), "empty is not absent").not.toBe(absent);
    expect(view(), "nor a file").not.toBe(file);
    expect(keyHash(), "for the key either").not.toBe(absentKey);
  });

  it("an absent directory created moves the view; created with the walk's names proves it", () => {
    const { root, record, trust, at } = setUp();
    rmSync(join(root, DIR), { recursive: true });
    record();
    expect(trust(), "recorded while absent").toBeNull();
    mkdirSync(join(root, DIR));
    expect(trust(), "created empty").toBe(NO_WRITER_WALK);
    writeFileSync(at("one.txt"), "x\n");
    expect(trust(), "created with a name").toBe(NO_WRITER_WALK);
  });

  it("the worktree root's listing reads as any other", () => {
    const { root } = setUp();
    const views = bareViews(root);
    const list = ["./", "test/t.test.ts"] as RelativePath[];
    const before = views(REF, list);
    expect(before).toBeDefined();
    expect(views(REF, list), "read again, unchanged").toBe(before);
    writeFileSync(join(root, "new-top.txt"), "x\n");
    expect(views(REF, list), "a name added at the root").not.toBe(before);
  });
});

/*
 * Review 025-w17 B2: a walk reads a directory's entries by kind too (a walk
 * selecting files skips a directory named `item.ts`), so each entry's kind
 * is part of the view. Reviews 025-w17-r2 B2 and B3 (the 025-58 redo): a
 * symlink at, above or inside the listed directory gives no view, so the
 * list is walked; names are serialized so no name stands for a delimiter.
 */
describe("a listing's view holds each entry's kind (review 025-w17 B2)", () => {
  it("an empty directory replaced by a file of its name moves the view", () => {
    const { record, trust, at } = setUp();
    mkdirSync(at("item.ts"));
    record();
    expect(trust(), "recorded").toBeNull();
    rmSync(at("item.ts"), { recursive: true });
    writeFileSync(at("item.ts"), "export const value = 2;\n");
    expect(trust(), "the same name, a file now").toBe(NO_WRITER_WALK);
    rmSync(at("item.ts"));
    mkdirSync(at("item.ts"));
    expect(trust(), "control: a directory of that name again").toBeNull();
  });

  it.skipIf(process.getuid?.() === 0)("a directory it cannot read gives no view", () => {
    const { root, view } = setUp();
    expect(view()).toBeDefined();
    chmodSync(join(root, DIR), 0o000);
    try {
      expect(view(), "unreadable: walked").toBeUndefined();
    } finally {
      chmodSync(join(root, DIR), 0o755);
    }
    expect(view()).toBeDefined();
  });

  it("a path that leaves the worktree gives no view", () => {
    const { root } = setUp();
    for (const path of ["../outside/", "data/../data/", "data//"]) {
      expect(bareViews(root)(REF, [path] as RelativePath[]), path).toBeUndefined();
    }
  });
});

describe("a symlink about a listing gives no view (review 025-w17-r2 B2, B3)", () => {
  it("a symlink among the entries, whatever it resolves to", () => {
    const { root, view, at } = setUp();
    mkdirSync(join(root, "src/real-dir"), { recursive: true });
    writeFileSync(join(root, "src/real.ts"), "x\n");
    const targets = {
      "a file": "../src/real.ts",
      "a directory": "../src/real-dir",
      dangling: "../src/none.ts",
      "a loop": "item.ts",
      "a newline-bearing target": "../src/foo\nbar",
    };
    for (const [name, target] of Object.entries(targets)) {
      rmSync(at("item.ts"), { recursive: true, force: true });
      symlinkSync(target, at("item.ts"));
      expect(view(), name).toBeUndefined();
    }
    rmSync(at("item.ts"));
    expect(view(), "control: the symlink removed").toBeDefined();
  });

  it("the listed directory a symlink to a directory of equal names", () => {
    const { root, view } = setUp();
    mkdirSync(join(root, "elsewhere"));
    for (const name of ["one.txt", "two.txt"]) writeFileSync(join(root, "elsewhere", name), "x\n");
    rmSync(join(root, DIR), { recursive: true });
    symlinkSync("elsewhere", join(root, DIR));
    expect(view()).toBeUndefined();
  });

  it("a symlink partway along the listed path, retargeted between equal directories", () => {
    const { root } = setUp();
    for (const side of ["a", "b"]) {
      mkdirSync(join(root, side, "subdir"), { recursive: true });
      writeFileSync(join(root, side, "subdir", "dep.ts"), `export const side = "${side}";\n`);
    }
    const list = ["link/subdir/", "test/t.test.ts"] as RelativePath[];
    const plain = ["a/subdir/", "test/t.test.ts"] as RelativePath[];
    symlinkSync("a", join(root, "link"));
    expect(bareViews(root)(REF, list), "through link -> a").toBeUndefined();
    rmSync(join(root, "link"));
    symlinkSync("b", join(root, "link"));
    expect(bareViews(root)(REF, list), "through link -> b").toBeUndefined();
    expect(bareViews(root)(REF, plain), "control: the plain path has a view").toBeDefined();
  });

  it("a dangling symlink partway gives no view; a missing plain parent reads absent", () => {
    const { root } = setUp();
    const list = ["link/subdir/", "test/t.test.ts"] as RelativePath[];
    const missing = bareViews(root)(REF, list);
    expect(missing, "nothing at link: absent").toBeDefined();
    symlinkSync("nowhere", join(root, "link"));
    expect(bareViews(root)(REF, list), "link dangling").toBeUndefined();
    rmSync(join(root, "link"));
    writeFileSync(join(root, "link"), "a file\n");
    expect(bareViews(root)(REF, list), "a file at link: absent below it").toBe(missing);
  });

  it("newline-bearing plain names give distinct views", () => {
    const { root, view, at } = setUp();
    const states = [["a", "bar\nz"], ["a\nbar", "z"], ["a", "bar", "z"], ["a\nbar\nz"]];
    const seen = states.map((names) => {
      rmSync(join(root, DIR), { recursive: true });
      mkdirSync(join(root, DIR));
      for (const name of names) writeFileSync(at(name), "x\n");
      return view();
    });
    for (const value of seen) expect(value).toBeDefined();
    expect(new Set(seen).size, "four directory states, four views").toBe(states.length);
  });
});

describe("equal worktrees read alike (row 025-58)", () => {
  it("equal plain content gives equal views; another name does not", () => {
    const repo = createRepo();
    const other = addWorktree(repo.main, repo.dir, "other");
    const list = [`${DIR}/`, `${DIR}/sub/`, "test/t.test.ts"] as RelativePath[];
    const views = [repo.main, other].map((root) => {
      mkdirSync(join(root, DIR, "sub"), { recursive: true });
      writeFileSync(join(root, DIR, "src.ts"), "x\n");
      return bareViews(root)(REF, list);
    });
    expect(views[0]).toBeDefined();
    expect(views[1]).toBe(views[0]);
    writeFileSync(join(other, DIR, "sub", "more.ts"), "x\n");
    expect(bareViews(other)(REF, list)).not.toBe(views[0]);
  });
});

/** Views at `root` whose cache hashes only the test file. */
function bareViews(root: string) {
  const keys = {
    installedOf: () => "fp-1",
    cache: { hashOf: (path: RelativePath) => (path === "test/t.test.ts" ? "h-t" : undefined) },
    index: { environment: () => "env-1", key: () => null },
    listingViews: liveListings(root),
  };
  return walkViews({ root: root as AbsolutePath, keys } as never);
}
