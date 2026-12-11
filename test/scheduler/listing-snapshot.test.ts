import {
  mkdirSync,
  mkdtempSync,
  renameSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { listingView } from "../../src/core/scheduler/listing-read.js";
import { forgetStartTouched, StartListings } from "../../src/core/scheduler/listing-view.js";
import { readListingViews } from "../../src/core/store/listing-views.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 025-58, rebuilt on row 025-65's rule: when the snapshot of listed
 * directories reads (`StartListings.check`, once, at the start's
 * reconciliation), what it counts as touched, and what the start's touch
 * hook deletes (`forgetStartTouched`).
 */

/**
 * A past time, a second earlier at each call: two edits within one coarse
 * timestamp tick move no ctime, and settling both to the same millisecond
 * would leave the identity as it was.
 */
let age = 60_000;
const old = () => {
  age += 1_000;
  return new Date(Date.now() - age);
};

function setUp() {
  const root = mkdtempSync(join(tmpdir(), "squeal-listing-")) as AbsolutePath;
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "data"));
  writeFileSync(join(root, "data/one.txt"), "x\n");
  const settle = () => utimesSync(join(root, "data"), old(), old());
  settle();
  // The root once: every listing resolves through it (review 025-58-r3 B1).
  utimesSync(root, old(), old());
  const store = open(fakeCommonDir());
  const listings = () =>
    new StartListings({ root, store, worktreeId: "A", now: () => Date.now() as never });
  const rows = () => readListingViews(connectionOf(store), "A");
  return { root, store, listings, rows, settle };
}

describe("the start's snapshot of listed directories (row 025-58)", () => {
  it("a named directory is pending, read by the next start, never touched by that read", () => {
    const { store, listings, rows } = setUp();
    const first = listings();
    store.transaction(() => first.name(["data/", "src/a.ts", "test/t.test.ts"] as RelativePath[]));
    expect([...rows().keys()].sort(), "listing paths and their components only").toEqual([
      "./",
      "data/",
    ]);
    expect(rows().get("data/" as RelativePath)).toMatchObject({ identity: null, listed: true });
    expect(rows().get("./" as RelativePath)).toMatchObject({ identity: null, listed: false });
    expect(first.viewOf("data" as RelativePath), "no start read it: no view").toBeUndefined();
    const second = listings();
    expect(second.viewOf("data" as RelativePath), "before the start's read").toBeUndefined();
    expect(
      store.transaction(() => second.check()),
      "pending: read, not touched",
    ).toEqual([]);
    expect(second.viewOf("data" as RelativePath)).toBeDefined();
    expect(second.check(), "once per process").toEqual([]);
  });

  it("a view is what the start read, not the directory now", () => {
    const { root, store, listings } = setUp();
    store.transaction(() => listings().name(["data/"] as RelativePath[]));
    const start = listings();
    store.transaction(() => start.check());
    const read = start.viewOf("data" as RelativePath);
    writeFileSync(join(root, "data/two.txt"), "x\n");
    expect(start.viewOf("data" as RelativePath)).toBe(read);
    expect(listingView(root, "data" as RelativePath)).not.toBe(read);
  });

  it("touched: a moved identity, the same entries or not", () => {
    const { root, store, listings, settle } = setUp();
    store.transaction(() => listings().name(["data/"] as RelativePath[]));
    const check = () => store.transaction(() => listings().check());
    expect(check()).toEqual([]);
    expect(check(), "unchanged").toEqual([]);
    writeFileSync(join(root, "data/tmp.txt"), "x\n");
    rmSync(join(root, "data/tmp.txt"));
    settle();
    expect(check(), "created and removed").toEqual(["data/"]);
    expect(check(), "read again: settled").toEqual([]);
    writeFileSync(join(root, "data/two.txt"), "x\n");
    settle();
    expect(check(), "another entry").toEqual(["data/"]);
    rmSync(join(root, "data/two.txt"));
    settle();
    expect(check(), "back to the earlier view: what a record stamped then names").toEqual([
      "data/",
    ]);
  });

  it("a racy read is touched at the next start, whatever it then reads", () => {
    const { root, store, listings } = setUp();
    store.transaction(() => listings().name(["data/"] as RelativePath[]));
    utimesSync(join(root, "data"), new Date(), new Date());
    expect(
      store.transaction(() => listings().check()),
      "pending",
    ).toEqual([]);
    const row = readListingViews(connectionOf(store), "A").get("data/" as RelativePath);
    expect(row?.trusted, "changed within the racy window").toBe(false);
    utimesSync(join(root, "data"), old(), old());
    utimesSync(join(root, "data"), old(), old());
    expect(store.transaction(() => listings().check())).toEqual(["data/"]);
  });

  it("a directory a symlink is about has an identity and no view", () => {
    const { root, store, listings } = setUp();
    mkdirSync(join(root, "real"));
    symlinkSync("real", join(root, "link"));
    store.transaction(() => listings().name(["link/"] as RelativePath[]));
    const start = listings();
    expect(store.transaction(() => start.check())).toEqual([]);
    expect(start.viewOf("link" as RelativePath)).toBeUndefined();
    expect(
      readListingViews(connectionOf(store), "A").get("link/" as RelativePath)?.identity,
    ).not.toBeNull();
  });

  it("an absent directory has a view, and appearing moves its identity", () => {
    const { root, store, listings } = setUp();
    store.transaction(() => listings().name(["gone/"] as RelativePath[]));
    const start = listings();
    expect(store.transaction(() => start.check())).toEqual([]);
    expect(start.viewOf("gone" as RelativePath)).toBeDefined();
    mkdirSync(join(root, "gone"));
    utimesSync(join(root, "gone"), old(), old());
    expect(
      store.transaction(() => listings().check()),
      "appeared: an entry of the root, which it resolves through",
    ).toEqual(["./", "gone/"]);
  });
});

describe("the components a listing resolves through (review 025-58-r3 B1)", () => {
  /** `a/b/data/` and `c/` listed, all aged, read once. */
  function chain() {
    const set = setUp();
    const { root, store, listings } = set;
    for (const dir of ["a/b/data", "c"]) mkdirSync(join(root, dir), { recursive: true });
    for (const dir of ["a/b/data", "a/b", "a", "c", ""]) utimesSync(join(root, dir), old(), old());
    store.transaction(() => listings().name(["a/b/data/", "c/"] as RelativePath[]));
    const check = () => store.transaction(() => listings().check());
    expect(check(), "pending: read, not touched").toEqual([]);
    return { ...set, check };
  }

  it("records each component once, by identity alone", () => {
    const { rows, check } = chain();
    expect(check(), "unchanged").toEqual([]);
    const byPath = Object.fromEntries([...rows()].map(([path, row]) => [path, row]));
    expect(Object.keys(byPath).sort()).toEqual(["./", "a/", "a/b/", "a/b/data/", "c/"]);
    for (const path of ["./", "a/", "a/b/"]) {
      expect(byPath[path], path).toMatchObject({ listed: false, view: null });
      expect(byPath[path]?.identity, path).not.toBeNull();
    }
    expect(byPath["a/b/data/"]?.view).not.toBeNull();
  });

  it("a component swapped and restored touches every listing below it, not one beside it", () => {
    const { root, check } = chain();
    renameSync(join(root, "a/b"), join(root, "a/park"));
    mkdirSync(join(root, "a/b/data"), { recursive: true });
    rmSync(join(root, "a/b"), { recursive: true });
    renameSync(join(root, "a/park"), join(root, "a/b"));
    utimesSync(join(root, "a"), old(), old());
    utimesSync(join(root, "a/b"), old(), old());
    const touched = check();
    expect(touched).toContain("a/");
    expect(touched).toContain("a/b/data/");
    expect(touched).not.toContain("c/");
    expect(touched).not.toContain("./");
  });

  it("the root moved touches every listing", () => {
    const { root, check } = chain();
    writeFileSync(join(root, "new.txt"), "x\n");
    utimesSync(root, old(), old());
    expect(check().sort()).toEqual(["./", "a/b/data/", "c/"]);
  });

  it("a listing with a component no row holds is touched, and the component recorded", () => {
    const { store, rows, check } = chain();
    connectionOf(store).run(
      "DELETE FROM worktree_listing_views WHERE worktree_id = 'A' AND path = 'a/'",
    );
    expect(check(), "a component's row gone: no proof").toEqual(["a/b/data/"]);
    expect(rows().get("a/" as RelativePath)?.identity).not.toBeNull();
    expect(check()).toEqual([]);
  });

  it("a component later named as a listing keeps its read, and gets a view at the next start", () => {
    const { store, listings, rows, check } = chain();
    const start = listings();
    store.transaction(() => start.check());
    const read = rows().get("a/" as RelativePath)?.identity;
    store.transaction(() => start.name(["a/"] as RelativePath[]));
    expect(rows().get("a/" as RelativePath)).toMatchObject({ identity: read, listed: true });
    expect(start.viewOf("a" as RelativePath), "no read of its entries yet").toBeUndefined();
    expect(check()).toEqual([]);
    expect(rows().get("a/" as RelativePath)?.view).not.toBeNull();
  });
});

describe("the start's touch hook (row 025-58)", () => {
  const REF = { project: "p", path: "test/t.test.ts" } as TestFileRef;
  const put = (store: ReturnType<typeof open>, ref: TestFileRef, paths: string[]) =>
    store.testFiles.put({
      testFile: ref,
      closure: assembleClosure({ testFile: ref, paths: paths as RelativePath[] }, []),
      updatedAt: 1 as never,
      updatedBy: "A" as never,
    });

  it("a touched path touches every ancestor listing, and deletes the lists naming one", () => {
    const { store, listings } = setUp();
    const other = { project: "p", path: "test/o.test.ts" } as TestFileRef;
    put(store, REF, [REF.path, "data/sub/"]);
    put(store, other, [other.path, "src/a.ts"]);
    const hook = listings();
    const forgot = store.transaction(() =>
      forgetStartTouched(hook, store, "A", ["data/sub/x.txt" as RelativePath]),
    );
    expect(forgot.sort()).toEqual(["./", "data/", "data/sub/", "data/sub/x.txt"]);
    expect(store.testFiles.get(REF), "names data/sub/").toBeNull();
    expect(store.testFiles.get(other)).not.toBeNull();
  });

  it("a touched listed directory touches its ancestors' listings too", () => {
    const { root, store, listings, settle } = setUp();
    put(store, REF, [REF.path, "./"]);
    store.transaction(() => listings().name(["data/"] as RelativePath[]));
    store.transaction(() => listings().check());
    writeFileSync(join(root, "data/tmp.txt"), "x\n");
    rmSync(join(root, "data/tmp.txt"));
    settle();
    const forgot = store.transaction(() => forgetStartTouched(listings(), store, "A", []));
    expect(forgot.sort()).toEqual(["./", "data/"]);
    expect(store.testFiles.get(REF), "names ./").toBeNull();
  });

  it("nothing touched: nothing forgotten", () => {
    const { store, listings } = setUp();
    put(store, REF, [REF.path, "data/"]);
    expect(store.transaction(() => forgetStartTouched(listings(), store, "A", []))).toEqual([]);
    expect(store.testFiles.get(REF)).not.toBeNull();
  });
});
