import { mkdirSync, mkdtempSync, rmSync, symlinkSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import {
  forgetStartTouched,
  listingView,
  StartListings,
} from "../../src/core/scheduler/listing-view.js";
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

const old = () => new Date(Date.now() - 60_000);

function setUp() {
  const root = mkdtempSync(join(tmpdir(), "squeal-listing-")) as AbsolutePath;
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "data"));
  writeFileSync(join(root, "data/one.txt"), "x\n");
  const settle = () => utimesSync(join(root, "data"), old(), old());
  settle();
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
    expect([...rows().keys()], "listing paths only").toEqual(["data/"]);
    expect(rows().get("data/" as RelativePath)?.identity).toBeNull();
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
      "appeared",
    ).toEqual(["gone/"]);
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
