import { describe, expect, it, vi } from "vitest";
import { selectNamedFiles } from "../../src/cli/named-selection.js";
import { readNamedSnapshot } from "../../src/cli/status-paths.js";
import type { DaemonSync } from "../../src/cli/status-sync.js";
import { namedResult } from "../../src/cli/status-wait-paths.js";
import { StoredWalks } from "../../src/cli/stored-walks.js";
import { directImportersOf } from "../../src/cli/wait/promotion.js";
import { hasClosurePathsTable, writeImportGraph } from "../../src/core/store/import-edges.js";
import { openStore } from "../../src/core/store/open.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import {
  answeringReaders,
  HELPER,
  HELPER_READERS,
  keys,
  READERS,
  START,
  storeClosures,
  TYPES,
} from "./source-path-fixture.js";
import { NOW, repoWith } from "./status-wait-fixture.js";

/*
 * Row 011-402 (gh-242): `squeal status <source path> --json`, three calls at
 * one revision, listed 688, 1 and 1 test files; the short lists carried
 * `selection.reason: "unsynced"`. A snapshot gives the daemon 750 ms
 * (`SETTLE_MS`) to answer its sync. When the daemon answers, the source path
 * selects from its key index (row 011-234); when it does not, by the stored
 * closures, one record per test file, valid only at its writer's current key
 * (001 D6's rule). Row 011-403: the fallback also reads the import walks
 * stored at this worktree's keys, whoever wrote them.
 *
 * Store: X, another worktree of the repository, wrote 12 of the 13 readers'
 * closures under keys W does not hold; W wrote one. Here all 13 import
 * `START`: the helper readers through `HELPER`, the rest directly.
 */

function sharedStore() {
  const { repo, store } = repoWith([], READERS);
  const w = repo.mainId;
  const x = repo.addWorktree("other").id;
  const [own, ...others] = READERS as [string, ...string[]];
  storeClosures(store, others, x);
  keys(store, x, others, "x1");
  storeClosures(store, [own], w);
  return { root: repo.main, store, w };
}

/** The walks W's daemon (or any at W's keys) stored for `paths`, each importing `START`. */
function storeWalks(store: Store, w: string, paths: readonly string[]) {
  const rows = store.testFileKeys.list(w);
  const keyOf = (path: string) => rows.find((r) => r.testFile.path === path)?.key as CheckKey;
  const imports = (path: string) =>
    HELPER_READERS.includes(path)
      ? [
          { path, sha1: "t", static: [HELPER], dynamic: [] },
          { path: HELPER, sha1: "h", static: [START], dynamic: [] },
          { path: START, sha1: "s", static: [], dynamic: [] },
        ]
      : [
          { path, sha1: "t", static: [], dynamic: [START] },
          { path: START, sha1: "s", static: [], dynamic: [] },
        ];
  const conn = connectionOf(store);
  conn.transaction(() =>
    writeImportGraph(conn, {
      now: NOW,
      walks: paths.map((path) => ({
        testFile: { project: "", path } as TestFileRef,
        key: keyOf(path),
        environment: "env" as never,
        imports: imports(path) as never,
      })),
      environments: [],
    }),
  );
}

/** A daemon whose sync is not answered within the snapshot's settle time. */
const late = (): DaemonSync => ({ current: () => ({ state: "pending" }), stop: () => {} });

async function snapshot(
  root: string,
  path: string,
  sync: NonNullable<Parameters<typeof readNamedSnapshot>[2]["sync"]>,
) {
  const read = await readNamedSnapshot(root, [path], { now: () => NOW, settleMs: 50, sync });
  if (read.outcome === "unavailable") throw new Error("unavailable");
  return read;
}

describe("a source path's selection at one revision (rows 011-402 and 011-403)", () => {
  it("lists 13 when the daemon answers in time and 1 by the closures alone when it does not", async () => {
    const { root } = sharedStore();
    const answered = await snapshot(root, START, answeringReaders().sync);
    const unanswered = await snapshot(root, START, late);
    expect(answered.selection.files).toHaveLength(13);
    expect(unanswered.selection.files).toHaveLength(1);
    expect(namedResult(unanswered)).toEqual({ result: "none", reason: "unsynced" });
  });

  it("lists 13 of 13 while unsynced from the walks stored at this worktree's keys", async () => {
    const { root, store, w } = sharedStore();
    storeWalks(store, w, READERS);
    const unanswered = await snapshot(root, START, late);
    expect(unanswered.selection.files.map((f) => f.path).sort()).toEqual([...READERS].sort());
    // Still unsynced, and so partial (row 011-401): the walks hold no run-time reads.
    expect(namedResult(unanswered)).toEqual({ result: "none", reason: "unsynced" });
  });

  it("reads only the closures for a path no stored walk visits", async () => {
    const { root, store, w } = sharedStore();
    storeWalks(store, w, READERS);
    // `TYPES` is in every stored closure and in no walk: W's own closure alone counts.
    const unanswered = await snapshot(root, TYPES, late);
    expect(unanswered.selection.files).toHaveLength(1);
    expect(namedResult(unanswered)).toEqual({ result: "none", reason: "unsynced" });
  });

  it("takes no walk stored at a key this worktree does not hold", async () => {
    const { root, store, w } = sharedStore();
    storeWalks(store, w, READERS);
    // W's keys move (an edit) and the walks at the new keys are not stored yet.
    keys(store, w, READERS, "w2");
    const unanswered = await snapshot(root, START, late);
    // Only the closure W wrote itself, which the store rule keeps at any key, as before.
    expect(unanswered.selection.files.map((f) => f.path)).toEqual([READERS[0]]);
  });

  it("a 0.1.737-shaped store without the table selects as today, with no SQL against the table when every row has a walk", async () => {
    const { root, store, w } = sharedStore();
    storeWalks(store, w, READERS);
    const conn = connectionOf(store);
    expect(hasClosurePathsTable(conn)).toBe(false);

    // Pin the state read: when every row has a walk in test_file_imports, StoredWalks never
    // queries test_file_closure_paths or checks sqlite_master for it.
    const spy = vi.spyOn(conn, "get");
    const walks = new StoredWalks();
    const rows = store.testFileKeys.list(w);
    expect(
      walks
        .readers(store, rows, START)
        .map((r) => r.testFile.path)
        .sort(),
    ).toEqual([...READERS].sort());
    const pathsSql = spy.mock.calls.filter(
      ([sql, ...params]) =>
        sql.includes("test_file_closure_paths") || params.includes("test_file_closure_paths"),
    );
    expect(pathsSql).toEqual([]);
    spy.mockRestore();

    // Even after keys move (every walk misses), a 0.1.737-shaped store without the table still
    // selects identically to today without throwing.
    keys(store, w, READERS, "w2");
    const unanswered = await snapshot(root, START, late);
    expect(unanswered.selection.files.map((f) => f.path)).toEqual([READERS[0]]);
  });

  it("a prune during a wait gives the wait the whole list or nothing", () => {
    const { repo, store } = repoWith([], READERS);
    const w = repo.mainId;
    const x = repo.addWorktree("other").id;
    const [own, target] = READERS as [string, string, ...string[]];
    storeClosures(
      store,
      READERS.filter((p) => p !== own),
      x,
    );
    keys(
      store,
      x,
      READERS.filter((p) => p !== own),
      "x1",
    );
    storeClosures(store, [own], w);
    keys(store, w, [target], "k2");
    const targetKey = `k2-${target}` as CheckKey;

    const conn = connectionOf(store);
    conn.transaction(() =>
      writeImportGraph(conn, {
        now: NOW,
        walks: [],
        environments: [],
        closurePaths: [
          {
            worktreeId: w,
            testFile: { project: "", path: target },
            key: targetKey,
            paths: [target, START],
          },
        ],
      }),
    );

    // StoredWalks.importers never reads test_file_closure_paths (direct promotion stays deferred).
    expect(directImportersOf(store, w, new StoredWalks())(START)).toEqual([]);

    // Pin that reading the paths list takes one SELECT statement per row.
    const getSpy = vi.spyOn(conn, "get");
    const before = selectNamedFiles(store, w, repo.main, repo.main, [START]);
    expect(before.files.map((f) => f.path)).toContain(target);
    const listReads = getSpy.mock.calls.filter(
      ([sql, ...params]) =>
        sql.includes("FROM test_file_closure_paths") &&
        params[2] === target &&
        params[3] === targetKey,
    );
    expect(listReads).toHaveLength(1);
    getSpy.mockRestore();

    // Second connection prunes target's row between the table check and the single SELECT:
    // the wait gets nothing (clean miss), never a half-written/corrupt decode.
    const store2 = openStore(repo.commonDir);
    if ("reason" in store2) throw new Error(store2.reason);
    const origGet = conn.get.bind(conn);
    const pruneSpy = vi.spyOn(conn, "get");
    try {
      const conn2 = connectionOf(store2);
      let pruned = false;
      pruneSpy.mockImplementation((sql, ...params) => {
        if (!pruned && sql.includes("FROM test_file_closure_paths") && params[2] === target) {
          pruned = true;
          conn2.transaction(() => {
            store2.testFileKeys.upsertMany([
              {
                worktreeId: w,
                testFile: { project: "", path: target },
                key: "k3" as CheckKey,
                revision: 2,
                pending: null,
              },
            ]);
            writeImportGraph(conn2, {
              now: NOW + 1,
              walks: [
                {
                  testFile: { project: "", path: target },
                  key: "kp" as CheckKey,
                  environment: "env" as never,
                  imports: [{ path: target, sha1: "t", static: [START], dynamic: [] }] as never,
                },
              ],
              environments: [],
            });
          });
        }
        return origGet(sql, ...params);
      });

      const afterPrune = selectNamedFiles(store, w, repo.main, repo.main, [START]);
      expect(pruned).toBe(true);
      expect(afterPrune.files.map((f) => f.path)).not.toContain(target);
    } finally {
      pruneSpy.mockRestore();
      store2.close();
    }
  });
});
