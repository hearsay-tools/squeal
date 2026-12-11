import { describe, expect, it } from "vitest";
import { CLOSURE_METHOD } from "../../src/core/keys/closure.js";
import {
  LIST_PACKAGES_TABLE,
  storedClosures,
  writeListPackages,
} from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { RunnerPackages } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "./helpers.js";

/* Row 025-59: the packages a shared list was walked with, and when they still hold. */

const REF = { project: "", path: "test/a.test.ts" };
const PATHS = ["src/a.ts", "test/a.test.ts"] as RelativePath[];
const PACKAGES: RunnerPackages = { imports: [{ from: "src", name: "ext" }], builtins: ["fs"] };

/** Writes `REF`'s row and its packages in one transaction, as `storeClosures` does. */
function write(store: Store, at: number, packages: RunnerPackages | undefined, by = "w1"): void {
  store.transaction(() => {
    store.testFiles.put({
      testFile: REF,
      closure: { testFile: REF, paths: PATHS, complete: true, method: CLOSURE_METHOD },
      updatedAt: at,
      updatedBy: by,
    });
    writeListPackages(connectionOf(store), [
      { testFile: REF, packages, updatedAt: at, updatedBy: by },
    ]);
  });
}

function storedOf(store: Store) {
  const record = store.testFiles.get(REF);
  if (record === null) throw new Error("no row");
  return storedClosures(store)(record);
}

function hasTable(store: Store): boolean {
  return (
    connectionOf(store).get(
      "SELECT 1 AS found FROM sqlite_master WHERE name = ?",
      LIST_PACKAGES_TABLE,
    ) !== null
  );
}

describe("a stored list's packages (row 025-59)", () => {
  it("are read with the row they were written with", () => {
    const store = open(fakeCommonDir());
    write(store, 1, PACKAGES);
    expect(storedOf(store)).toEqual({ testFile: REF, paths: PATHS, packages: PACKAGES });
  });

  it("make no table until a list has packages, and a rolled-back write leaves none", () => {
    const store = open(fakeCommonDir());
    write(store, 1, undefined);
    expect(hasTable(store)).toBe(false);
    expect(storedOf(store)).toEqual({ testFile: REF, paths: PATHS });
    expect(() =>
      store.transaction(() => {
        writeListPackages(connectionOf(store), [
          { testFile: REF, packages: PACKAGES, updatedAt: 1, updatedBy: "w1" },
        ]);
        throw new Error("rolled back");
      }),
    ).toThrow("rolled back");
    expect(hasTable(store)).toBe(false);
  });

  it("go with a later write of the row without packages, by this release or another worktree", () => {
    const store = open(fakeCommonDir());
    write(store, 1, PACKAGES);
    write(store, 2, undefined);
    expect(storedOf(store)).toEqual({ testFile: REF, paths: PATHS });
    expect(connectionOf(store).get(`SELECT 1 AS found FROM ${LIST_PACKAGES_TABLE}`)).toBeNull();
    write(store, 3, PACKAGES);
    // Another worktree's write in the same millisecond, by a release that keeps no packages.
    store.testFiles.put({
      testFile: REF,
      closure: { testFile: REF, paths: PATHS, complete: true, method: CLOSURE_METHOD },
      updatedAt: 3,
      updatedBy: "w2",
    });
    expect(storedOf(store)).toEqual({ testFile: REF, paths: PATHS });
  });

  it("are not read for a record the row no longer is, nor when malformed", () => {
    const store = open(fakeCommonDir());
    write(store, 1, PACKAGES);
    const record = store.testFiles.get(REF);
    if (record === null) throw new Error("no row");
    write(store, 2, { imports: [{ from: "src", name: "ext2" }], builtins: [] });
    expect(storedClosures(store)(record)).toEqual({ testFile: REF, paths: PATHS });
    connectionOf(store).run(`UPDATE ${LIST_PACKAGES_TABLE} SET packages = '{"imports":[1]}'`);
    expect(storedOf(store)).toEqual({ testFile: REF, paths: PATHS });
  });
});
