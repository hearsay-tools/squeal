import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { Listings } from "../../src/core/keys/observed.js";
import { listTrust, NO_WRITER_WALK } from "../../src/core/scheduler/proven-walks.js";
import { walkViews } from "../../src/core/scheduler/walk-view.js";
import { writeOwnWalks } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { createRepo, openRepoStore } from "./repo.js";

/*
 * Row 025-58 (spec 025 D21): the own-walk view (`walk-view.ts`) reads a
 * listing path as the key does, on demand, so a list naming a directory the
 * stat cache never lists has a view and this worktree's unchanged walk
 * proves it. Read through `listTrust`, a stat cache and an index standing in
 * for the keys, as `own-walk-rule.test.ts` does. `data/` is any directory.
 */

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
    expect(view(), "the cache holds no listing path; the view lists it on demand").toBeDefined();
    record();
    expect(trust()).toBeNull();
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

  it("an absent directory and a file at its path read alike, as the key reads them", () => {
    const { root, view, record, trust } = setUp();
    const keyHash = () => new Listings(() => [], root as AbsolutePath).hashOf(DIR as RelativePath);
    const present = keyHash();
    record();
    rmSync(join(root, DIR), { recursive: true });
    const absent = view();
    const absentKey = keyHash();
    expect(absent, "absent: the key's absent marker, never no view").toBeDefined();
    expect(trust(), "the directory removed").toBe(NO_WRITER_WALK);
    writeFileSync(join(root, DIR), "a file\n");
    expect(view(), "a file at the path lists as absent").toBe(absent);
    expect(keyHash(), "and the key reads it so").toBe(absentKey);
    expect(absentKey).not.toBe(present);
    rmSync(join(root, DIR));
    mkdirSync(join(root, DIR));
    expect(view(), "empty is not absent").not.toBe(absent);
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
    const keys = {
      installedOf: () => "fp-1",
      cache: { hashOf: (path: RelativePath) => (path === "test/t.test.ts" ? "h-t" : undefined) },
      index: { environment: () => "env-1", key: () => null },
    };
    const views = walkViews({ root: root as AbsolutePath, keys } as never);
    const list = ["./", "test/t.test.ts"] as RelativePath[];
    const before = views(REF, list);
    expect(before).toBeDefined();
    expect(views(REF, list), "read again, unchanged").toBe(before);
    writeFileSync(join(root, "new-top.txt"), "x\n");
    expect(views(REF, list), "a name added at the root").not.toBe(before);
  });
});
