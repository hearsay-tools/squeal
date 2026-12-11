import { rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  LISTING_VIEWS_TABLE,
  type ListingRecord,
  readListingViews,
  writeListingViews,
} from "../../src/core/store/listing-views.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { fakeCommonDir, open, tempDir, worktree } from "./helpers.js";

/*
 * Row 025-58: this worktree's listed directories as its last start read them
 * (`worktree_listing_views`). Additive: a store without the table reads none
 * and the first write makes it; a removed worktree's rows go at a prune.
 */

const record = (path: string, over: Partial<ListingRecord> = {}): ListingRecord => ({
  path: path as RelativePath,
  identity: "1/2/3",
  trusted: true,
  listed: true,
  view: "v",
  ...over,
});

const hasTable = (store: ReturnType<typeof open>) =>
  connectionOf(store).get(
    "SELECT 1 AS found FROM sqlite_master WHERE name = ?",
    LISTING_VIEWS_TABLE,
  ) !== null;

describe("worktree_listing_views (row 025-58)", () => {
  it("reads none without the table, which the first write makes; rows round-trip per worktree", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    expect(readListingViews(conn, "A").size).toBe(0);
    expect(hasTable(store), "a read makes nothing").toBe(false);
    writeListingViews(conn, "A", [], 1);
    expect(hasTable(store), "nor an empty write").toBe(false);
    const pending = record("data/", { identity: null, view: null });
    const racy = record("./", { trusted: false, listed: false, view: null });
    store.transaction(() => writeListingViews(conn, "A", [pending, racy], 1));
    store.transaction(() => writeListingViews(conn, "B", [record("data/")], 1));
    expect([...readListingViews(conn, "A").values()]).toEqual([racy, pending]);
    expect([...readListingViews(conn, "B").values()]).toEqual([record("data/")]);
    store.transaction(() => writeListingViews(conn, "A", [record("data/")], 2));
    expect(readListingViews(conn, "A").get("data/" as RelativePath)).toEqual(record("data/"));
  });

  it("a table an earlier candidate made without `listed` reads as none; the first write replaces it", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    conn.db.exec(`CREATE TABLE ${LISTING_VIEWS_TABLE} (
      worktree_id TEXT NOT NULL, path TEXT NOT NULL, identity TEXT, trusted INTEGER NOT NULL,
      view TEXT, recorded_at INTEGER NOT NULL, PRIMARY KEY (worktree_id, path)
    ) STRICT, WITHOUT ROWID`);
    conn.run(`INSERT INTO ${LISTING_VIEWS_TABLE} VALUES ('A', 'data/', '1/2/3', 1, 'v', 1)`);
    expect(readListingViews(conn, "A").size, "its rows certify nothing").toBe(0);
    store.transaction(() => writeListingViews(conn, "A", [record("src/")], 2));
    expect([...readListingViews(conn, "A").keys()]).toEqual(["src/"]);
  });

  it("a rolled-back write takes the table it made away again", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    expect(() =>
      store.transaction(() => {
        writeListingViews(conn, "A", [record("data/")], 1);
        throw new Error("rolled back");
      }),
    ).toThrow("rolled back");
    expect(hasTable(store)).toBe(false);
  });

  it("goes with its removed worktree at a prune; a live worktree's rows stay", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    for (const id of ["gone", "kept"]) {
      const root = tempDir();
      writeFileSync(join(root, ".git"), "gitdir: elsewhere\n");
      if (id === "gone") rmSync(join(root, ".git"));
      store.worktrees.upsert(worktree(id, root));
      store.transaction(() => writeListingViews(conn, id, [record("data/")], 1));
    }
    store.prune({ now: Date.now(), retentionDays: 7, maxSizeMb: null });
    expect(store.worktrees.get("gone"), "the worktree went").toBeNull();
    expect(readListingViews(conn, "gone").size, "and its listings").toBe(0);
    expect(readListingViews(conn, "kept").size).toBe(1);
  });

  it("a worktree removed before any listing was recorded prunes with no table", () => {
    const store = open(fakeCommonDir());
    store.worktrees.upsert(worktree("gone", join(tempDir(), "none")));
    store.prune({ now: Date.now(), retentionDays: 7, maxSizeMb: null });
    expect(store.worktrees.get("gone")).toBeNull();
    expect(hasTable(store)).toBe(false);
  });
});
