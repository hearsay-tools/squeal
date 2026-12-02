import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  encodeImports,
  type FetchedPart,
  type ImportGraphSource,
  type KeyedWalk,
  MAX_WALK_MEMO_ENTRIES,
  recordImportGraph,
  writeImportGraph,
} from "../../src/core/store/import-edges.js";
import { newestStoredWalk, storedWalkKeys } from "../../src/core/store/import-graph.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { FileImports, RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open, tempDir, worktree } from "./helpers.js";

const { deflateSpy } = vi.hoisted(() => ({
  deflateSpy: vi.fn(),
}));

vi.mock("node:zlib", async (importOriginal) => {
  const actual = await importOriginal<typeof import("node:zlib")>();
  return {
    ...actual,
    deflateRawSync: (...args: Parameters<typeof actual.deflateRawSync>) => {
      deflateSpy(...args);
      return actual.deflateRawSync(...args);
    },
  };
});

const T: TestFileRef = { project: "", path: "test/a.test.ts" };

class Tree {
  readonly keys = new Map<string, string>();
  readonly environments = new Map<string, { hash: string; files: string[] }>([
    ["", { hash: "env-1", files: [] }],
  ]);
  now = 1_000;

  constructor(
    readonly store: Store,
    readonly id: string,
  ) {
    store.worktrees.upsert(worktree(id, tempDir("squeal-import-repeats-")));
  }

  key(ref: TestFileRef, key: string | null): void {
    if (key === null) this.keys.delete(`${ref.project}\0${ref.path}`);
    else this.keys.set(`${ref.project}\0${ref.path}`, key);
    this.store.testFileKeys.upsertMany([
      { worktreeId: this.id, testFile: ref, key, revision: 1, pending: null },
    ]);
  }

  source(): ImportGraphSource {
    return {
      store: this.store,
      now: () => this.now,
      keys: {
        index: {
          environment: (project) => this.environments.get(project)?.hash,
          key: (ref) => this.keys.get(`${ref.project}\0${ref.path}`) ?? null,
        },
        environmentFiles: (project) => this.environments.get(project)?.files ?? [],
      },
    };
  }

  record(fetched: FetchedPart): void {
    recordImportGraph(this.source(), fetched);
  }
}

const fileImports = (
  path: string,
  targets: { static?: string[]; dynamic?: string[]; sha1?: string },
): FileImports => ({
  path,
  sha1: targets.sha1 ?? "sha-1",
  static: targets.static ?? [],
  dynamic: targets.dynamic ?? [],
});

const closure = (ref: TestFileRef, ...files: FileImports[]): FetchedPart => ({
  closures: [{ testFile: ref, paths: [], imports: files }],
});

const environment = (
  project: string,
  extra: Partial<RunnerEnvironment> = {},
): RunnerEnvironment => ({
  project,
  runnerName: "vitest",
  runnerVersion: "5",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
  ...extra,
});

beforeEach(() => {
  deflateSpy.mockClear();
});

describe("row 12: whether today's DELETE removes rows when this worktree's key did not change", () => {
  it("removes another worktree's orphaned row even when this worktree's key did not change", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const w1 = new Tree(store, "w1");
    const w2 = new Tree(store, "w2");

    w1.now = 1_000;
    w1.key(T, "key-1");
    w1.record({
      environments: [environment("", { roots: ["vitest.config.ts"] })],
      ...closure(T, fileImports("src/a.ts", { static: ["src/b.ts"] })),
    });

    w2.now = 2_000;
    w2.environments.set("", { hash: "env-2", files: [] });
    w2.key(T, "key-2");
    w2.record({
      environments: [environment("", { roots: ["vitest.config.ts"] })],
      ...closure(T, fileImports("src/a.ts", { static: ["src/c.ts"] })),
    });

    expect(storedWalkKeys(store)).toEqual(new Set([`\0${T.path}\0key-1`, `\0${T.path}\0key-2`]));
    expect(newestStoredWalk(store)(T)?.recordedAt).toBe(2_000);

    // w2 moves to key-1 (or null) without calling writeImportGraph: key-2 is now unreferenced.
    w2.key(T, "key-1");

    // w1 records again at its unchanged key-1: today's DELETE removes w2's orphaned key-2 and env-2.
    const runSpy = vi.spyOn(conn, "run");
    w1.record(closure(T, fileImports("src/a.ts", { static: ["src/b.ts"] })));

    const deleteIndex = runSpy.mock.calls.findIndex(([sql]) =>
      sql.includes("DELETE FROM test_file_imports"),
    );
    expect(deleteIndex).toBeGreaterThanOrEqual(0);
    expect(runSpy.mock.results[deleteIndex]?.value).toBe(1);
    expect(storedWalkKeys(store)).toEqual(new Set([`\0${T.path}\0key-1`]));
    expect(newestStoredWalk(store)(T)?.recordedAt).toBe(1_000);
    expect(conn.all("SELECT environment FROM environment_walks")).toEqual([
      { environment: "env-1" },
    ]);
  });

  it("removes a removed worktree's row even when this worktree's key did not change", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const w1 = new Tree(store, "w1");
    const w2 = new Tree(store, "w2");

    w1.key(T, "key-1");
    w1.record(closure(T, fileImports("src/a.ts", { static: ["src/b.ts"] })));

    w2.key(T, "key-2");
    w2.record(closure(T, fileImports("src/a.ts", { static: ["src/c.ts"] })));

    // worktrees.remove clears worktree-scoped tables, leaving key-2 in test_file_imports.
    store.worktrees.remove("w2");
    expect(storedWalkKeys(store)).toEqual(new Set([`\0${T.path}\0key-1`, `\0${T.path}\0key-2`]));

    // w1 records again at its unchanged key-1: today's DELETE removes the removed worktree's row.
    const runSpy = vi.spyOn(conn, "run");
    w1.record(closure(T, fileImports("src/a.ts", { static: ["src/b.ts"] })));

    const deleteIndex = runSpy.mock.calls.findIndex(([sql]) =>
      sql.includes("DELETE FROM test_file_imports"),
    );
    expect(deleteIndex).toBeGreaterThanOrEqual(0);
    expect(runSpy.mock.results[deleteIndex]?.value).toBe(1);
    expect(storedWalkKeys(store)).toEqual(new Set([`\0${T.path}\0key-1`]));
  });
});

describe("row 1: walk-hash memo in writeImportGraph (025-44)", () => {
  it("cleans closure paths on an equal-walk copy and on an existing-row skip", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    const peer = new Tree(store, "peer");
    const walk = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    const expected = Buffer.from(encodeImports(walk));
    const paths = (key: string) => {
      peer.key(T, key);
      conn.transaction(() =>
        writeImportGraph(conn, {
          now: 1_500,
          walks: [],
          environments: [],
          closurePaths: [{ worktreeId: "peer", testFile: T, key, paths: ["src/a.ts"] }],
        }),
      );
    };

    tree.key(T, "key-1");
    tree.record(closure(T, ...walk));
    paths("key-2");
    expect(conn.all("SELECT key FROM test_file_closure_paths")).toEqual([{ key: "key-2" }]);

    // The verified copy must still perform the real walk's path cleanup.
    tree.key(T, "key-2");
    deflateSpy.mockClear();
    tree.record(closure(T, ...walk));
    expect(deflateSpy).not.toHaveBeenCalled();
    expect(conn.all("SELECT key FROM test_file_closure_paths")).toEqual([]);
    expect(conn.all("SELECT key FROM test_file_imports")).toEqual([{ key: "key-2" }]);

    // Both cleanups leave the newly remembered walk usable on the next copy.
    tree.key(T, "key-3");
    deflateSpy.mockClear();
    tree.record(closure(T, ...walk));
    expect(deflateSpy).not.toHaveBeenCalled();
    expect(
      Buffer.from(conn.get("SELECT imports FROM test_file_imports")?.imports as Uint8Array),
    ).toEqual(expected);

    paths("key-4");
    // An older writer can add a walk without cleaning the additive paths table.
    conn.run(
      `INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)
       VALUES (?, ?, ?, ?, ?, ?)`,
      T.project,
      T.path,
      "key-4",
      "env-1",
      expected,
      2_000,
    );
    tree.key(T, "key-4");
    deflateSpy.mockClear();
    tree.record(closure(T, ...walk));
    expect(deflateSpy).not.toHaveBeenCalled();
    expect(conn.all("SELECT key FROM test_file_closure_paths")).toEqual([]);
    expect(conn.all("SELECT key FROM test_file_imports")).toEqual([{ key: "key-4" }]);

    // The skipped insertion did not promote key-4. Cleanup removed the old
    // memo source key-3; the next write must fall back, never serve stale bytes.
    tree.key(T, "key-5");
    deflateSpy.mockClear();
    tree.record(closure(T, ...walk));
    expect(deflateSpy).toHaveBeenCalledTimes(1);
    expect(
      Buffer.from(conn.get("SELECT imports FROM test_file_imports")?.imports as Uint8Array),
    ).toEqual(expected);
  });

  it("copies an equal serialized walk at a new key without compressing again and leaves byte-equal rows", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    const walkV1 = [
      fileImports("src/index.ts", {
        sha1: "body-v1",
        static: ["src/a.ts"],
        dynamic: ["src/lazy.ts"],
      }),
    ];
    // Same serialized imports, different file sha1 (body edit without import change).
    const walkV2 = [
      fileImports("src/index.ts", {
        sha1: "body-v2",
        static: ["src/a.ts"],
        dynamic: ["src/lazy.ts"],
      }),
    ];
    const expectedBytes = Buffer.from(encodeImports(walkV1));
    deflateSpy.mockClear();

    tree.now = 1_000;
    tree.key(T, "key-1");
    tree.record(closure(T, ...walkV1));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    // Move to key-2 and env-2 with an equal walk: reads & verifies key-1's blob, 0 deflates.
    deflateSpy.mockClear();
    const getSpy = vi.spyOn(conn, "get");
    const runSpy = vi.spyOn(conn, "run");
    tree.now = 2_000;
    tree.environments.set("", { hash: "env-2", files: [] });
    tree.key(T, "key-2");
    tree.record(closure(T, ...walkV2));

    expect(deflateSpy).toHaveBeenCalledTimes(0);
    expect(
      getSpy.mock.calls.some(([sql]) =>
        sql.includes(
          "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        ),
      ),
    ).toBe(true);
    expect(
      runSpy.mock.calls.some(
        ([sql]) =>
          sql.includes("INSERT INTO test_file_imports") &&
          sql.includes("VALUES (?, ?, ?, ?, ?, ?)"),
      ),
    ).toBe(true);

    const row2 = conn.get(
      "SELECT environment, imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-2",
    );
    expect(row2).not.toBeNull();
    expect(row2?.environment).toBe("env-2");
    expect(row2?.recorded_at).toBe(2_000);
    expect(Buffer.compare(Buffer.from(row2?.imports as Uint8Array), expectedBytes)).toBe(0);
    // key-1 was removed by DELETE once key-2 was written.
    expect(storedWalkKeys(store)).toEqual(new Set([`\0${T.path}\0key-2`]));

    // Move to key-3: memo now points at key-2, still 0 deflates.
    deflateSpy.mockClear();
    tree.now = 3_000;
    tree.key(T, "key-3");
    tree.record(closure(T, ...walkV2));

    expect(deflateSpy).toHaveBeenCalledTimes(0);
    const row3 = conn.get(
      "SELECT environment, imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-3",
    );
    expect(row3?.recorded_at).toBe(3_000);
    expect(Buffer.compare(Buffer.from(row3?.imports as Uint8Array), expectedBytes)).toBe(0);
  });

  it("a changed walk is compressed again", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    const walkA = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    const walkB = [fileImports("src/index.ts", { static: ["src/a.ts", "src/b.ts"] })];
    const expectedB = Buffer.from(encodeImports(walkB));
    deflateSpy.mockClear();

    tree.key(T, "key-1");
    tree.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    deflateSpy.mockClear();
    tree.key(T, "key-2");
    tree.record(closure(T, ...walkB));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    const row = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-2",
    );
    expect(Buffer.compare(Buffer.from(row?.imports as Uint8Array), expectedB)).toBe(0);

    // Next equal walkB at key-3 reuses key-2 without compressing again.
    deflateSpy.mockClear();
    tree.key(T, "key-3");
    tree.record(closure(T, ...walkB));
    expect(deflateSpy).toHaveBeenCalledTimes(0);
    const row3 = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-3",
    );
    expect(Buffer.compare(Buffer.from(row3?.imports as Uint8Array), expectedB)).toBe(0);
  });

  it("falls back to encodeImports when the previously stored row is gone", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    const walkA = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    const expectedA = Buffer.from(encodeImports(walkA));
    deflateSpy.mockClear();

    tree.key(T, "key-1");
    tree.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    // The referenced row vanishes externally.
    conn.run("DELETE FROM test_file_imports");

    deflateSpy.mockClear();
    tree.key(T, "key-2");
    tree.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    const row2 = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-2",
    );
    expect(Buffer.compare(Buffer.from(row2?.imports as Uint8Array), expectedA)).toBe(0);

    // Memo now points at key-2; next move to key-3 skips compression again.
    deflateSpy.mockClear();
    tree.key(T, "key-3");
    tree.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(0);
  });

  it("a rolled-back walk at the remembered key is not copied", () => {
    const commonDir = fakeCommonDir();
    const storeA = open(commonDir);
    const storeB = open(commonDir);
    const connA = connectionOf(storeA);
    const w1 = new Tree(storeA, "w1");
    const w2 = new Tree(storeB, "w2");

    // Same two FileImports in opposite order: legitimately share key-1, different serialized bytes.
    const walkX = [fileImports("src/a.ts", { static: ["src/b.ts"] }), fileImports("src/b.ts", {})];
    const walkY = [fileImports("src/b.ts", {}), fileImports("src/a.ts", { static: ["src/b.ts"] })];
    const bytesX = Buffer.from(encodeImports(walkX));
    const bytesY = Buffer.from(encodeImports(walkY));
    expect(Buffer.compare(bytesX, bytesY)).not.toBe(0);

    // 1. connA writes walkX at key-1 inside a transaction that rolls back.
    w1.key(T, "key-1");
    expect(() =>
      connA.transaction(() => {
        writeImportGraph(connA, {
          now: 1_000,
          walks: [{ testFile: T, key: "key-1", environment: "env-1", imports: walkX }],
          environments: [],
        });
        throw new Error("rollback");
      }),
    ).toThrow("rollback");

    // 2. connB commits walkY at key-1.
    w2.now = 1_500;
    w2.key(T, "key-1");
    w2.record(closure(T, ...walkY));

    // 3. connA writes walkX at key-2 with new environment and timestamp: must not copy walkY.
    deflateSpy.mockClear();
    w1.now = 2_000;
    w1.environments.set("", { hash: "env-2", files: [] });
    w1.key(T, "key-2");
    w1.record(closure(T, ...walkX));

    expect(deflateSpy).toHaveBeenCalledTimes(1);
    const row2 = connA.get(
      "SELECT environment, imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-2",
    );
    expect(row2?.environment).toBe("env-2");
    expect(row2?.recorded_at).toBe(2_000);
    expect(Buffer.compare(Buffer.from(row2?.imports as Uint8Array), bytesX)).toBe(0);
  });

  it("a row deleted and recreated by another connection with another walk at the remembered key is not copied", () => {
    const commonDir = fakeCommonDir();
    const storeA = open(commonDir);
    const storeB = open(commonDir);
    const connA = connectionOf(storeA);
    const connB = connectionOf(storeB);
    const w1 = new Tree(storeA, "w1");
    const w2 = new Tree(storeB, "w2");

    const walkX = [fileImports("src/a.ts", { static: ["src/b.ts"] }), fileImports("src/b.ts", {})];
    const walkY = [fileImports("src/b.ts", {}), fileImports("src/a.ts", { static: ["src/b.ts"] })];
    const bytesX = Buffer.from(encodeImports(walkX));
    const bytesY = Buffer.from(encodeImports(walkY));
    expect(Buffer.compare(bytesX, bytesY)).not.toBe(0);

    // 1. connA commits walkX at key-1 (remembered in connA's memo).
    w1.now = 1_000;
    w1.key(T, "key-1");
    w1.record(closure(T, ...walkX));

    // 2. key-1 becomes unreferenced, connB deletes it through normal DELETE, then recreates key-1 with walkY.
    w1.key(T, "key-2");
    w2.now = 1_200;
    w2.key(T, "key-other");
    w2.record(closure(T, ...walkY));
    expect(
      connB.get(
        "SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        "",
        T.path,
        "key-1",
      ),
    ).toBeNull();

    w2.now = 1_500;
    w2.key(T, "key-1");
    w2.record(closure(T, ...walkY));

    // 3. connA writes walkX at key-2 with new environment and timestamp: must not copy walkY.
    deflateSpy.mockClear();
    w1.now = 2_000;
    w1.environments.set("", { hash: "env-2", files: [] });
    w1.record(closure(T, ...walkX));

    expect(deflateSpy).toHaveBeenCalledTimes(1);
    const row2 = connA.get(
      "SELECT environment, imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-2",
    );
    expect(row2?.environment).toBe("env-2");
    expect(row2?.recorded_at).toBe(2_000);
    expect(Buffer.compare(Buffer.from(row2?.imports as Uint8Array), bytesX)).toBe(0);
  });

  it("a new connection compresses again", () => {
    const commonDir = fakeCommonDir();
    const storeA = open(commonDir);
    const storeB = open(commonDir);
    const treeA = new Tree(storeA, "w1");
    const treeB = new Tree(storeB, "w2");
    const walkA = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    deflateSpy.mockClear();

    treeA.key(T, "key-1");
    treeA.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    // Second connection has its own empty memo: compresses once, then reuses.
    deflateSpy.mockClear();
    treeB.key(T, "key-2");
    treeB.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    deflateSpy.mockClear();
    treeB.key(T, "key-3");
    treeB.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(0);
  });

  it("evicts the oldest test file once the per-connection memo exceeds MAX_WALK_MEMO_ENTRIES", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const w1 = new Tree(store, "w1");
    const walkA = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    const total = MAX_WALK_MEMO_ENTRIES + 1;
    const walks: KeyedWalk[] = [];
    for (let i = 0; i < total; i++) {
      walks.push({
        testFile: { project: "", path: `test/bound/f-${i}.test.ts` },
        key: `k1-${i}`,
        environment: "env-1",
        imports: walkA,
      });
    }
    conn.transaction(() => writeImportGraph(conn, { now: 1_000, walks, environments: [] }));

    // Entry 0 was evicted by entry MAX_WALK_MEMO_ENTRIES -> must compress again at a new key.
    const oldest: TestFileRef = { project: "", path: "test/bound/f-0.test.ts" };
    w1.key(oldest, "k2-0");
    deflateSpy.mockClear();
    conn.transaction(() =>
      writeImportGraph(conn, {
        now: 2_000,
        walks: [{ testFile: oldest, key: "k2-0", environment: "env-1", imports: walkA }],
        environments: [],
      }),
    );
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    // Most recent entry is still in the memo -> skips compression at a new key.
    const newest: TestFileRef = {
      project: "",
      path: `test/bound/f-${MAX_WALK_MEMO_ENTRIES}.test.ts`,
    };
    w1.key(newest, "k2-newest");
    deflateSpy.mockClear();
    conn.transaction(() =>
      writeImportGraph(conn, {
        now: 2_000,
        walks: [{ testFile: newest, key: "k2-newest", environment: "env-1", imports: walkA }],
        environments: [],
      }),
    );
    expect(deflateSpy).toHaveBeenCalledTimes(0);
  });

  it("two daemons on one store leave today's rows", () => {
    const commonDir = fakeCommonDir();
    const storeA = open(commonDir);
    const storeB = open(commonDir);
    const connA = connectionOf(storeA);
    const connB = connectionOf(storeB);
    const w1 = new Tree(storeA, "w1");
    const w2 = new Tree(storeB, "w2");

    const walkA = [fileImports("src/index.ts", { static: ["src/a.ts"] })];
    const walkB = [fileImports("src/index.ts", { static: ["src/b.ts"] })];
    const bytesA = Buffer.from(encodeImports(walkA));
    const bytesB = Buffer.from(encodeImports(walkB));
    deflateSpy.mockClear();

    // Interleaved writes: w1 writes key-1, w2 writes key-2.
    w1.now = 1_000;
    w1.key(T, "key-1");
    w1.record(closure(T, ...walkA));

    w2.now = 1_500;
    w2.key(T, "key-2");
    w2.record(closure(T, ...walkB));
    expect(deflateSpy).toHaveBeenCalledTimes(2);

    // w1 moves its key to key-3; before w1 records, w2 records key-4 and deletes unreferenced key-1.
    w1.key(T, "key-3");
    deflateSpy.mockClear();
    w2.now = 2_000;
    w2.key(T, "key-4");
    w2.record(closure(T, ...walkB));
    // w2 copied from key-2 (0 deflates) and cleaned up both key-1 and key-2.
    expect(deflateSpy).toHaveBeenCalledTimes(0);
    expect(storedWalkKeys(storeA)).toEqual(new Set([`\0${T.path}\0key-4`]));

    // Now w1 records key-3: its memo pointed at key-1 which w2 deleted, so w1 falls back cleanly.
    deflateSpy.mockClear();
    w1.now = 2_500;
    w1.record(closure(T, ...walkA));
    expect(deflateSpy).toHaveBeenCalledTimes(1);

    // Both rows exist with exact bytes and timestamps.
    const rowA = connA.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-3",
    );
    const rowB = connB.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-4",
    );
    expect(rowA?.recorded_at).toBe(2_500);
    expect(Buffer.compare(Buffer.from(rowA?.imports as Uint8Array), bytesA)).toBe(0);
    expect(rowB?.recorded_at).toBe(2_000);
    expect(Buffer.compare(Buffer.from(rowB?.imports as Uint8Array), bytesB)).toBe(0);

    // Race on the same key: connB wins ON CONFLICT with walkB while connA tries walkA.
    // connA must not point its memo at the lost key and later copy connB's bytes into a new key.
    const origGet = connA.get.bind(connA);
    let raced = false;
    const getSpy = vi.spyOn(connA, "get").mockImplementation((sql, ...params) => {
      const row = origGet(sql, ...params);
      if (!raced && row === null && sql.includes("FROM test_file_imports")) {
        raced = true;
        connB.transaction(() =>
          writeImportGraph(connB, {
            now: 3_000,
            walks: [{ testFile: T, key: "key-race", environment: "env-1", imports: walkB }],
            environments: [],
          }),
        );
      }
      return row;
    });
    const freshWalk = [fileImports("src/index.ts", { static: ["src/fresh.ts"] })];
    const bytesFresh = Buffer.from(encodeImports(freshWalk));
    w1.key(T, "key-race");
    writeImportGraph(connA, {
      now: 3_100,
      walks: [{ testFile: T, key: "key-race", environment: "env-1", imports: freshWalk }],
      environments: [],
    });
    getSpy.mockRestore();
    expect(raced).toBe(true);

    // key-race keeps connB's bytes; connA next writes freshWalk at key-after and must NOT copy walkB.
    const rowRace = connA.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-race",
    );
    expect(rowRace?.recorded_at).toBe(3_000);
    expect(Buffer.compare(Buffer.from(rowRace?.imports as Uint8Array), bytesB)).toBe(0);

    deflateSpy.mockClear();
    w1.now = 3_200;
    w1.key(T, "key-after");
    w1.record(closure(T, ...freshWalk));
    expect(deflateSpy).toHaveBeenCalledTimes(1);
    const rowAfter = connA.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-after",
    );
    expect(rowAfter?.recorded_at).toBe(3_200);
    expect(Buffer.compare(Buffer.from(rowAfter?.imports as Uint8Array), bytesFresh)).toBe(0);
  });

  it("skips compression across a suite-sized batch (2,700 test files) when keys move with equal walks", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const w1 = new Tree(store, "w1");
    const count = 2_700;
    const refs: TestFileRef[] = [];
    const walks1: KeyedWalk[] = [];
    const walks2: KeyedWalk[] = [];
    for (let i = 0; i < count; i++) {
      const ref: TestFileRef = { project: "", path: `test/suite/file-${i}.test.ts` };
      refs.push(ref);
      const imports = [fileImports(`src/mod-${i % 100}.ts`, { static: [`src/dep-${i % 50}.ts`] })];
      walks1.push({ testFile: ref, key: `key-a-${i}`, environment: "env-1", imports });
      walks2.push({ testFile: ref, key: `key-b-${i}`, environment: "env-1", imports });
    }
    store.testFileKeys.upsertMany(
      refs.map((testFile, i) => ({
        worktreeId: w1.id,
        testFile,
        key: `key-a-${i}`,
        revision: 1,
        pending: null,
      })),
    );

    deflateSpy.mockClear();
    conn.transaction(() => writeImportGraph(conn, { now: 1_000, walks: walks1, environments: [] }));
    expect(deflateSpy).toHaveBeenCalledTimes(count);

    store.testFileKeys.upsertMany(
      refs.map((testFile, i) => ({
        worktreeId: w1.id,
        testFile,
        key: `key-b-${i}`,
        revision: 2,
        pending: null,
      })),
    );
    deflateSpy.mockClear();
    conn.transaction(() => writeImportGraph(conn, { now: 2_000, walks: walks2, environments: [] }));
    expect(deflateSpy).toHaveBeenCalledTimes(0);

    // Spot-check first, middle, and last rows are byte-equal to encodeImports.
    for (const i of [0, Math.floor(count / 2), count - 1]) {
      const walk = walks2[i];
      if (walk === undefined) continue;
      const row = conn.get(
        "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
        "",
        walk.testFile.path,
        walk.key,
      );
      expect(row?.recorded_at).toBe(2_000);
      expect(
        Buffer.compare(
          Buffer.from(row?.imports as Uint8Array),
          Buffer.from(encodeImports(walk.imports)),
        ),
      ).toBe(0);
    }
  });
});
