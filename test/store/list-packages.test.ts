import { describe, expect, it } from "vitest";
import { CLOSURE_METHOD } from "../../src/core/keys/closure.js";
import {
  LIST_PACKAGES_TABLE,
  type ListView,
  storedClosures,
  writeListPackages,
} from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { RunnerPackages } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import type { TestFileRecord } from "../../src/core/types/store-records.js";
import { fakeCommonDir, open } from "./helpers.js";

/*
 * Row 025-59 and its repair R2 (review 025-w17 B1, S1): the packages a
 * shared list was walked with are read only where the view of the stored
 * list here is the view they were walked at. The view stands in for
 * `walkViews` (`walk-view.ts`): the listed paths and their bytes here.
 */

const REF = { project: "", path: "test/a.test.ts" };
const PATHS = ["src/a.ts", "test/a.test.ts"] as RelativePath[];
const PACKAGES: RunnerPackages = { imports: [{ from: "src", name: "ext" }], builtins: ["fs"] };

/** A worktree whose listed files hold `bytes`: the view names the list and those bytes. */
const viewAt =
  (bytes: string): ListView =>
  (_ref, list) =>
    `${list.join(",")}@${bytes}`;

function record(paths = PATHS, at = 1, by = "w1"): TestFileRecord {
  return {
    testFile: REF,
    closure: { testFile: REF, paths, complete: true, method: CLOSURE_METHOD },
    updatedAt: at,
    updatedBy: by,
  };
}

/** A walk's write of `REF`'s row, its packages and its view, in one transaction, as `storeClosures`. */
function walk(store: Store, packages: RunnerPackages | undefined, bytes = "v1", at = 1): void {
  store.transaction(() => {
    store.testFiles.put(record(PATHS, at));
    writeListPackages(connectionOf(store), [
      { testFile: REF, packages, view: viewAt(bytes)(REF, PATHS) },
    ]);
  });
}

function storedOf(store: Store, bytes = "v1") {
  const row = store.testFiles.get(REF);
  if (row === null) throw new Error("no row");
  return storedClosures(store, viewAt(bytes))(row);
}

function hasTable(store: Store): boolean {
  return (
    connectionOf(store).get(
      "SELECT 1 AS found FROM sqlite_master WHERE name = ?",
      LIST_PACKAGES_TABLE,
    ) !== null
  );
}

const BARE = { testFile: REF, paths: PATHS };

describe("a stored list's packages (row 025-59, repair R2)", () => {
  it("are read where the view here is the view they were walked at", () => {
    const store = open(fakeCommonDir());
    walk(store, PACKAGES);
    expect(storedOf(store)).toEqual({ ...BARE, packages: PACKAGES });
    // Other bytes here (another worktree's, an edit since): the list alone.
    expect(storedOf(store, "v2")).toEqual(BARE);
    // No view here (a present file not hashed yet): the list alone.
    const row = store.testFiles.get(REF);
    if (row === null) throw new Error("no row");
    expect(storedClosures(store, () => undefined)(row)).toEqual(BARE);
  });

  it("make no table until a list has packages and a view, and a rolled-back write leaves none", () => {
    const store = open(fakeCommonDir());
    walk(store, undefined);
    expect(hasTable(store)).toBe(false);
    expect(storedOf(store)).toEqual(BARE);
    store.transaction(() => {
      writeListPackages(connectionOf(store), [
        { testFile: REF, packages: PACKAGES, view: undefined },
      ]);
    });
    expect(hasTable(store)).toBe(false);
    expect(() =>
      store.transaction(() => {
        writeListPackages(connectionOf(store), [{ testFile: REF, packages: PACKAGES, view: "v" }]);
        throw new Error("rolled back");
      }),
    ).toThrow("rolled back");
    expect(hasTable(store)).toBe(false);
  });

  it("go with a later walk that found none, or found them with no view", () => {
    const store = open(fakeCommonDir());
    walk(store, PACKAGES);
    walk(store, undefined, "v1", 2);
    expect(storedOf(store)).toEqual(BARE);
    expect(connectionOf(store).get(`SELECT 1 AS found FROM ${LIST_PACKAGES_TABLE}`)).toBeNull();
    walk(store, PACKAGES, "v1", 3);
    store.transaction(() => {
      writeListPackages(connectionOf(store), [
        { testFile: REF, packages: PACKAGES, view: undefined },
      ]);
    });
    expect(storedOf(store)).toEqual(BARE);
  });

  it("S1: a walkless rewrite with the same writer, time and list attaches them only on their view", () => {
    const store = open(fakeCommonDir());
    walk(store, PACKAGES);
    // As a release that keeps no packages writes it: the very same tuple.
    store.testFiles.put(record());
    expect(storedOf(store, "v2")).toEqual(BARE);
    // The bytes the walk read are the bytes here: a walk returns these packages again.
    expect(storedOf(store)).toEqual({ ...BARE, packages: PACKAGES });
  });

  it("S1: a list deleted and written again, or replaced by another list, keeps no other view's packages", () => {
    const store = open(fakeCommonDir());
    walk(store, PACKAGES);
    store.testFiles.remove(REF);
    store.testFiles.put(record(PATHS, 1, "w2"));
    expect(storedOf(store, "v2")).toEqual(BARE);
    expect(storedOf(store)).toEqual({ ...BARE, packages: PACKAGES });
    const other = ["src/b.ts", "test/a.test.ts"] as RelativePath[];
    store.testFiles.put(record(other, 1));
    const row = store.testFiles.get(REF);
    if (row === null) throw new Error("no row");
    expect(storedClosures(store, viewAt("v1"))(row)).toEqual({ testFile: REF, paths: other });
  });

  it("are not read when malformed", () => {
    const store = open(fakeCommonDir());
    walk(store, PACKAGES);
    connectionOf(store).run(`UPDATE ${LIST_PACKAGES_TABLE} SET packages = '{"imports":[1]}'`);
    expect(storedOf(store)).toEqual(BARE);
  });

  it("ignore a table the unreleased names-only candidate made", () => {
    const store = open(fakeCommonDir());
    walk(store, undefined);
    connectionOf(store).db.exec(`
      CREATE TABLE test_file_list_packages (
        project TEXT NOT NULL, path TEXT NOT NULL, packages TEXT NOT NULL,
        list_updated_at INTEGER NOT NULL, list_updated_by TEXT NOT NULL,
        PRIMARY KEY (project, path)) STRICT, WITHOUT ROWID;`);
    connectionOf(store).run(
      "INSERT INTO test_file_list_packages VALUES ('', ?, ?, 1, 'w1')",
      REF.path,
      JSON.stringify(PACKAGES),
    );
    expect(storedOf(store)).toEqual(BARE);
    walk(store, PACKAGES);
    expect(storedOf(store)).toEqual({ ...BARE, packages: PACKAGES });
  });
});
