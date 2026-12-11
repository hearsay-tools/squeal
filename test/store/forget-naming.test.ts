import { describe, expect, it } from "vitest";
import { CLOSURE_METHOD } from "../../src/core/keys/closure.js";
import { forgetListsNaming } from "../../src/core/store/forget-lists.js";
import { IMPORT_GRAPH_TABLES } from "../../src/core/store/import-edges.js";
import { LIST_PACKAGES_TABLE, writeListPackages } from "../../src/core/store/list-packages.js";
import {
  LIST_WALKS_TABLE,
  OWN_WALKS_TABLE,
  writeListWalks,
  writeOwnWalks,
} from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open, worktree } from "./helpers.js";

/*
 * Row 025-65, repair 2 (the human, 2026-12-11: "Delete records instead"):
 * `forgetListsNaming` deletes every stored list naming a touched
 * path, with its package view, its recorded walk and that walk, and the
 * worktree's own-walk record; nothing else.
 */

const P = "src/a.ts" as RelativePath;
const ref = (path: string, project = ""): TestFileRef => ({ project, path });
const NAMES = ref("test/a.test.ts");
const OTHER_PROJECT = ref("test/a.test.ts", "web");
const SPARE = ref("test/b.test.ts");
/** A list whose one path holds `"src/a.ts"` inside an escaped quote: the same text, another path. */
const QUOTED = ref("test/q.test.ts");
const LISTS: [TestFileRef, string[]][] = [
  [NAMES, [NAMES.path, P]],
  [OTHER_PROJECT, [OTHER_PROJECT.path, "src/z.ts", P]],
  [SPARE, [SPARE.path, "src/a.tsx", "src/b.ts"]],
  [QUOTED, [QUOTED.path, `x",${JSON.stringify(P)}`]],
];
const keyOf = (r: TestFileRef) => `key-${r.project}-${r.path}` as CheckKey;

function seed(store: Store): void {
  for (const id of ["w1", "w2"]) store.worktrees.upsert(worktree(id, `/tmp/forget-${id}`));
  const conn = connectionOf(store);
  for (const sql of Object.values(IMPORT_GRAPH_TABLES)) conn.db.exec(sql);
  store.transaction(() => {
    for (const [testFile, paths] of LISTS) {
      store.testFiles.put({
        testFile,
        closure: {
          testFile,
          paths: paths as RelativePath[],
          complete: true,
          method: CLOSURE_METHOD,
        },
        updatedAt: 1,
        updatedBy: "w1",
      });
      conn.run(
        `INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)
         VALUES (?, ?, ?, 'e', x'00', 1), (?, ?, ?, 'e', x'00', 1)`,
        testFile.project,
        testFile.path,
        keyOf(testFile),
        testFile.project,
        testFile.path,
        `${keyOf(testFile)}-older`,
      );
    }
    writeListPackages(
      conn,
      LISTS.map(([testFile]) => ({
        testFile,
        packages: { imports: [], builtins: [] },
        view: "v",
      })),
    );
    writeListWalks(
      conn,
      LISTS.map(([testFile, paths]) => ({
        testFile,
        key: keyOf(testFile),
        walkHash: "h",
        paths: paths as RelativePath[],
        updatedAt: 1,
        updatedBy: "w1",
      })),
      [],
      1,
    );
    for (const id of ["w1", "w2"]) {
      writeOwnWalks(
        conn,
        id,
        LISTS.map(([testFile]) => ({ testFile, key: keyOf(testFile), view: "v" })),
        [],
        1,
      );
    }
  });
}

/** Each table's rows, as `project:path` (and the key or worktree where the table has one). */
function rows(store: Store): Record<string, string[]> {
  const conn = connectionOf(store);
  const of = (sql: string) =>
    conn
      .all(sql)
      .map((r) => Object.values(r).join(":"))
      .sort();
  return {
    lists: of("SELECT project, path FROM test_files"),
    packages: of(`SELECT project, path FROM ${LIST_PACKAGES_TABLE}`),
    listWalks: of(`SELECT project, path FROM ${LIST_WALKS_TABLE}`),
    walks: of("SELECT project, path, key FROM test_file_imports"),
    ownWalks: of(`SELECT worktree_id, project, path FROM ${OWN_WALKS_TABLE}`),
  };
}

const id = (r: TestFileRef) => `${r.project}:${r.path}`;

describe("forgetListsNaming (row 025-65, repair 2)", () => {
  it("deletes each list naming the path, in every project, and only its records", () => {
    const store = open(fakeCommonDir());
    seed(store);
    const forgotten = store.transaction(() => forgetListsNaming(store, [P], "w1"));
    expect(forgotten.map(id).sort()).toEqual([id(NAMES), id(OTHER_PROJECT)].sort());
    const kept = [SPARE, QUOTED].map(id).sort();
    const after = rows(store);
    expect(after.lists).toEqual(kept);
    expect(after.packages).toEqual(kept);
    expect(after.listWalks).toEqual(kept);
    // The recorded walk goes; a walk at another key, which proves no list, stays.
    expect(after.walks).toEqual(
      [
        ...[NAMES, OTHER_PROJECT].map((r) => `${id(r)}:${keyOf(r)}-older`),
        ...[SPARE, QUOTED].flatMap((r) => [`${id(r)}:${keyOf(r)}`, `${id(r)}:${keyOf(r)}-older`]),
      ].sort(),
    );
    // The own walks of this worktree go; another worktree's are its own to keep.
    expect(after.ownWalks).toEqual(
      [...kept.map((k) => `w1:${k}`), ...LISTS.map(([r]) => `w2:${id(r)}`)].sort(),
    );
  });

  it("finds the same lists past the per-path tests, by one read of every list", () => {
    const store = open(fakeCommonDir());
    seed(store);
    const many = [P, ...Array.from({ length: 40 }, (_, i) => `src/none-${i}.ts` as RelativePath)];
    const forgotten = store.transaction(() => forgetListsNaming(store, many, "w1"));
    expect(forgotten.map(id).sort()).toEqual([id(NAMES), id(OTHER_PROJECT)].sort());
    expect(rows(store).lists).toEqual([SPARE, QUOTED].map(id).sort());
  });

  it("no path: nothing deleted, and no query", () => {
    const store = open(fakeCommonDir());
    seed(store);
    const before = rows(store);
    const conn = connectionOf(store);
    let queries = 0;
    const { all, get, run } = conn;
    conn.all = (...args) => {
      queries += 1;
      return all.apply(conn, args);
    };
    conn.get = (...args) => {
      queries += 1;
      return get.apply(conn, args);
    };
    conn.run = (...args) => {
      queries += 1;
      return run.apply(conn, args);
    };
    expect(forgetListsNaming(store, [], "w1")).toEqual([]);
    expect(queries).toBe(0);
    for (const name of ["all", "get", "run"]) Reflect.deleteProperty(conn, name);
    expect(rows(store)).toEqual(before);
  });

  it("a rolled-back transaction keeps every record", () => {
    const store = open(fakeCommonDir());
    seed(store);
    const before = rows(store);
    expect(() =>
      store.transaction(() => {
        forgetListsNaming(store, [P], "w1");
        throw new Error("the stat write fails");
      }),
    ).toThrow("the stat write fails");
    expect(rows(store)).toEqual(before);
  });
});
