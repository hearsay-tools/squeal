import { describe, expect, it, vi } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import type { SchedulerContext } from "../../src/core/scheduler/context.js";
import { storeClosures } from "../../src/core/scheduler/revision.js";
import {
  encodeImports,
  type FetchedPart,
  type ImportGraphSource,
  recordImportGraph,
  writeImportGraph,
} from "../../src/core/store/import-edges.js";
import { readImportGraph } from "../../src/core/store/import-graph.js";
import { SCHEMA_VERSION, userVersion } from "../../src/core/store/schema.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { FileImports, RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open, tempDir, worktree } from "./helpers.js";

/*
 * Spec 015 D11 "New stored data" under R2's rule (review 0.1.415-r2):
 * stored import edges belong to a test file's result key. A walk is
 * written with the closure its key was set from, and read only while that
 * key is the worktree's current key for the file; setup and config walks
 * are read only through a key row, at the environment hash it names.
 */

const T: TestFileRef = { project: "", path: "test/a.test.ts" };

/** One worktree whose daemon keyed its test files: its current keys, and each project's hash. */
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
    store.worktrees.upsert(worktree(id, tempDir("squeal-import-graph-")));
  }

  /** The worktree's current key for `ref`, as its daemon stores it. */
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

  graph() {
    return readImportGraph(this.store, this.id);
  }
}

const imports = (
  path: string,
  targets: { static?: string[]; dynamic?: string[] },
): FileImports => ({
  path,
  sha1: "walked",
  static: targets.static ?? [],
  dynamic: targets.dynamic ?? [],
});

/** A runner closure of `ref` whose walk read `files`. */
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

const targetsOf = (tree: Tree, path: string, ref = T) => tree.graph().walk(ref)?.imports.get(path);

describe("walks by result key (R2)", () => {
  it("writes a closure's walk under its test file's key, static and dynamic apart, and reads it while that key is current", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.key(T, "key-1");
    tree.record(
      closure(T, imports("src/index.ts", { static: ["src/a.ts"], dynamic: ["src/lazy.ts"] })),
    );

    expect(targetsOf(tree, "src/index.ts")).toEqual({
      static: ["src/a.ts"],
      dynamic: ["src/lazy.ts"],
    });
    const rows = connectionOf(tree.store).all(
      "SELECT project, path, key, environment FROM test_file_imports",
    );
    expect(rows).toEqual([{ project: "", path: T.path, key: "key-1", environment: "env-1" }]);
  });

  it("shares a walk with every worktree at the same key, and gives none to a worktree at another", () => {
    const store = open(fakeCommonDir());
    const one = new Tree(store, "w1");
    const same = new Tree(store, "w2");
    const other = new Tree(store, "w3");
    one.key(T, "key-1");
    same.key(T, "key-1");
    other.key(T, "key-2");
    one.record(closure(T, imports("src/gateway.ts", { static: ["src/leaf.ts"] })));

    expect(targetsOf(same, "src/gateway.ts")?.static).toEqual(["src/leaf.ts"]);
    expect(other.graph().walk(T)).toBeUndefined();
    // Another key's walk never replaces it: each key owns its own.
    other.record(closure(T, imports("src/gateway.ts", { static: ["src/leaf.js"] })));
    expect(targetsOf(one, "src/gateway.ts")?.static).toEqual(["src/leaf.ts"]);
    expect(targetsOf(other, "src/gateway.ts")?.static).toEqual(["src/leaf.js"]);
  });

  it("reads none once the worktree's key moved, until a walk is written with the new key", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.key(T, "key-1");
    tree.record(closure(T, imports("src/index.ts", { static: ["src/a.ts"] })));
    tree.key(T, "key-2");
    expect(tree.graph().walk(T)).toBeUndefined();

    tree.record(closure(T, imports("src/index.ts", { static: ["src/b.ts"] })));
    expect(targetsOf(tree, "src/index.ts")?.static).toEqual(["src/b.ts"]);
    // No worktree holds key-1 now: its walk went with the new one.
    const keys = connectionOf(tree.store).all("SELECT key FROM test_file_imports");
    expect(keys).toEqual([{ key: "key-2" }]);
  });

  it("keeps a walk another worktree's key still holds", () => {
    const store = open(fakeCommonDir());
    const one = new Tree(store, "w1");
    const two = new Tree(store, "w2");
    one.key(T, "key-1");
    two.key(T, "key-1");
    one.record(closure(T, imports("src/index.ts", { static: ["src/a.ts"] })));
    one.key(T, "key-2");
    one.record(closure(T, imports("src/index.ts", { static: ["src/b.ts"] })));

    expect(targetsOf(two, "src/index.ts")?.static).toEqual(["src/a.ts"]);
  });

  it("writes nothing for a test file with no key", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.record(closure(T, imports("src/index.ts", {})));
    expect(tree.graph().walk(T)).toBeUndefined();
  });
});

describe("setup chains through the key row (R2)", () => {
  const config = imports("vitest.config.ts", { static: ["src/reporter.ts"] });
  const setup = imports("test/setup.ts", { static: ["src/env.ts"] });
  const unit = (roots: string[]) =>
    environment("", {
      roots,
      imports: [config, setup],
      files: ["test/setup.ts", "vitest.config.ts"],
    });

  it("reads a project's setup and config walks at the environment hash the test file's key names", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.environments.set("", { hash: "env-1", files: ["test/setup.ts", "vitest.config.ts"] });
    tree.record({ environments: [unit(["test/setup.ts", "vitest.config.ts"])] });
    tree.key(T, "key-1");
    tree.record(closure(T));

    const walked = tree.graph().walk(T)?.environment;
    expect(walked?.files).toEqual(["test/setup.ts", "vitest.config.ts"]);
    expect(walked?.roots).toEqual(["test/setup.ts", "vitest.config.ts"]);
    expect(walked?.imports.get("vitest.config.ts")?.static).toEqual(["src/reporter.ts"]);
    expect(walked?.imports.get("test/setup.ts")?.static).toEqual(["src/env.ts"]);
  });

  it("gives a key row whose environment walk was never stored no setup chain", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.key(T, "key-1");
    tree.record(closure(T));
    expect(tree.graph().walk(T)).toMatchObject({ environment: undefined });
  });

  it("drops the environment walks no key row names and no project reads now", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.record({ environments: [unit(["vitest.config.ts"])] });
    tree.key(T, "key-1");
    tree.record(closure(T));
    tree.environments.set("", { hash: "env-2", files: [] });
    tree.record({ environments: [unit(["vitest.config.ts"])] });
    tree.key(T, "key-2");
    tree.record(closure(T));

    const rows = connectionOf(tree.store).all("SELECT environment FROM environment_walks");
    expect(rows).toEqual([{ environment: "env-2" }]);
  });
});

describe("storeClosures (015-108, R2)", () => {
  it("stores the closures, and their walks under the keys just set, in one transaction", () => {
    const tree = new Tree(open(fakeCommonDir()), "w1");
    tree.key(T, "key-1");
    const assembled = assembleClosure({ testFile: T, paths: ["src/index.ts"] }, []);
    const source = tree.source();
    const index = { ...source.keys.index, closure: () => assembled };
    const context = { ...source, worktreeId: tree.id, keys: { ...source.keys, index } };

    storeClosures(context as unknown as SchedulerContext, [T], {
      ...closure(T, imports("src/index.ts", { static: ["src/a.ts"] })),
      environments: [environment("")],
    });

    expect(tree.store.testFiles.get(T)?.closure.paths).toEqual(["src/index.ts", "test/a.test.ts"]);
    expect(targetsOf(tree, "src/index.ts")?.static).toEqual(["src/a.ts"]);
  });
});

describe("the main store's schema (015-108, R2)", () => {
  it("reads nothing from a store no daemon of this version wrote, and keeps its user_version", () => {
    const commonDir = fakeCommonDir();
    const tree = new Tree(open(commonDir), "w1");
    tree.key(T, "key-1");
    expect(tree.graph().walk(T)).toBeUndefined();
    const tables = () =>
      connectionOf(tree.store)
        .all("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .map((row) => row.name);
    expect(tables()).not.toContain("test_file_imports");

    tree.record(closure(T, imports("src/index.ts", { static: ["src/a.ts"] })));
    expect(tables()).toEqual(expect.arrayContaining(["test_file_imports", "environment_walks"]));
    expect(userVersion(connectionOf(tree.store).db)).toBe(SCHEMA_VERSION);
    // Opened again, as an older daemon of the same schema opens it: unchanged.
    expect(userVersion(connectionOf(open(commonDir)).db)).toBe(SCHEMA_VERSION);
  });

  it("stores nothing, and throws nothing, through a store not opened by openStore", () => {
    const store = open(fakeCommonDir());
    const tree = new Tree(store, "w1");
    tree.key(T, "key-1");
    recordImportGraph(
      { ...tree.source(), store: new Proxy(store, {}) },
      closure(T, imports("src/index.ts", {})),
    );
    expect(
      connectionOf(store).all("SELECT name FROM sqlite_master WHERE name = 'test_file_imports'"),
    ).toEqual([]);
  });
});

/** Counts `encodeImports` calls against `files` (`writeImportGraph` touches `imports` only there). */
function tracked(files: readonly FileImports[]): {
  readonly files: readonly FileImports[];
  reads(): number;
} {
  let count = 0;
  const proxy = new Proxy(files, {
    get(target, prop, receiver) {
      if (prop === "map") count++;
      return Reflect.get(target, prop, receiver);
    },
  });
  return { files: proxy, reads: () => count };
}

describe("skipping encoding and INSERT for stored walks (025-41, #349)", () => {
  it("a stored walk is not encoded and not written", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    tree.key(T, "key-1");
    const firstImports = [imports("src/index.ts", { static: ["src/a.ts"] })];
    const first = tracked(firstImports);
    tree.record({ closures: [{ testFile: T, paths: [], imports: first.files }] });
    expect(first.reads()).toBe(1);

    const before = conn.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-1",
    );
    expect(before).not.toBeNull();

    tree.now = 2_000;
    const second = tracked([imports("src/index.ts", { static: ["src/other.ts"] })]);
    const runSpy = vi.spyOn(conn, "run");
    tree.record({ closures: [{ testFile: T, paths: [], imports: second.files }] });

    expect(second.reads()).toBe(0);
    const sqls = runSpy.mock.calls.map(([sql]) => sql);
    expect(sqls.some((sql) => sql.includes("INSERT INTO test_file_imports"))).toBe(false);
    expect(sqls.some((sql) => sql.includes("DELETE FROM test_file_imports"))).toBe(true);

    const after = conn.get(
      "SELECT imports, recorded_at FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-1",
    );
    expect(
      Buffer.compare(
        Buffer.from(after?.imports as Uint8Array),
        Buffer.from(before?.imports as Uint8Array),
      ),
    ).toBe(0);
    expect(after?.recorded_at).toBe(1_000);
  });

  it("a stored environment walk is not encoded and not written", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    tree.environments.set("", { hash: "env-1", files: ["vitest.config.ts"] });
    const firstImports = [imports("vitest.config.ts", { static: ["src/reporter.ts"] })];
    const first = tracked(firstImports);
    tree.record({
      environments: [environment("", { roots: ["vitest.config.ts"], imports: first.files })],
    });
    expect(first.reads()).toBe(1);

    const before = conn.get(
      "SELECT files, roots, imports, recorded_at FROM environment_walks WHERE project = ? AND environment = ?",
      "",
      "env-1",
    );
    expect(before).not.toBeNull();

    tree.now = 2_000;
    tree.environments.set("", { hash: "env-1", files: ["other.config.ts"] });
    const second = tracked([imports("vitest.config.ts", { static: ["src/other.ts"] })]);
    const runSpy = vi.spyOn(conn, "run");
    tree.record({
      environments: [environment("", { roots: ["other.config.ts"], imports: second.files })],
    });

    expect(second.reads()).toBe(0);
    const sqls = runSpy.mock.calls.map(([sql]) => sql);
    expect(sqls.some((sql) => sql.includes("INSERT INTO environment_walks"))).toBe(false);

    const after = conn.get(
      "SELECT files, roots, imports, recorded_at FROM environment_walks WHERE project = ? AND environment = ?",
      "",
      "env-1",
    );
    expect(
      Buffer.compare(
        Buffer.from(after?.imports as Uint8Array),
        Buffer.from(before?.imports as Uint8Array),
      ),
    ).toBe(0);
    expect(after?.files).toBe(before?.files);
    expect(after?.roots).toBe(before?.roots);
    expect(after?.recorded_at).toBe(1_000);
  });

  it("a new walk is stored with today's bytes", () => {
    const store = open(fakeCommonDir());
    const conn = connectionOf(store);
    const tree = new Tree(store, "w1");
    tree.environments.set("", { hash: "env-1", files: ["vitest.config.ts"] });
    const envImports = [imports("vitest.config.ts", { static: ["src/reporter.ts"] })];
    const walkImports = [
      imports("src/index.ts", { static: ["src/a.ts"], dynamic: ["src/lazy.ts"] }),
    ];
    tree.key(T, "key-1");
    tree.record({
      environments: [environment("", { roots: ["vitest.config.ts"], imports: envImports })],
      closures: [{ testFile: T, paths: [], imports: walkImports }],
    });

    const walkRow = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      "",
      T.path,
      "key-1",
    );
    const envRow = conn.get(
      "SELECT imports FROM environment_walks WHERE project = ? AND environment = ?",
      "",
      "env-1",
    );
    expect(
      Buffer.compare(
        Buffer.from(walkRow?.imports as Uint8Array),
        Buffer.from(encodeImports(walkImports)),
      ),
    ).toBe(0);
    expect(
      Buffer.compare(
        Buffer.from(envRow?.imports as Uint8Array),
        Buffer.from(encodeImports(envImports)),
      ),
    ).toBe(0);
  });

  it("two connections recording the same key at once leave one row with one writer's bytes and neither fails", () => {
    const commonDir = fakeCommonDir();
    const storeA = open(commonDir);
    const storeB = open(commonDir);
    const connA = connectionOf(storeA);
    const connB = connectionOf(storeB);

    const envImportsA = [imports("vitest.config.ts", { static: ["src/a.ts"] })];
    const envImportsB = [imports("vitest.config.ts", { static: ["src/b.ts"] })];
    const walkImportsA = [imports("src/index.ts", { static: ["src/a.ts"] })];
    const walkImportsB = [imports("src/index.ts", { static: ["src/b.ts"] })];

    const origGet = connA.get.bind(connA);
    let interleavedEnv = false;
    let interleavedWalk = false;
    vi.spyOn(connA, "get").mockImplementation((sql, ...params) => {
      const row = origGet(sql, ...params);
      if (!interleavedEnv && row === null && sql.includes("FROM environment_walks")) {
        interleavedEnv = true;
        connB.transaction(() =>
          writeImportGraph(connB, {
            now: 1_000,
            walks: [],
            environments: [
              {
                project: "",
                hash: "env-1",
                files: ["vitest.config.ts"],
                roots: ["vitest.config.ts"],
                imports: envImportsB,
              },
            ],
          }),
        );
      } else if (!interleavedWalk && row === null && sql.includes("FROM test_file_imports")) {
        interleavedWalk = true;
        connB.transaction(() =>
          writeImportGraph(connB, {
            now: 1_000,
            walks: [{ testFile: T, key: "key-1", environment: "env-1", imports: walkImportsB }],
            environments: [],
          }),
        );
      }
      return row;
    });

    // Direct call without an outer BEGIN IMMEDIATE lets connB commit between SELECT 1 and INSERT.
    writeImportGraph(connA, {
      now: 2_000,
      walks: [{ testFile: T, key: "key-1", environment: "env-1", imports: walkImportsA }],
      environments: [
        {
          project: "",
          hash: "env-1",
          files: ["vitest.config.ts"],
          roots: ["vitest.config.ts"],
          imports: envImportsA,
        },
      ],
    });

    expect(interleavedEnv).toBe(true);
    expect(interleavedWalk).toBe(true);

    const walkRows = connA.all("SELECT imports, recorded_at FROM test_file_imports");
    expect(walkRows).toHaveLength(1);
    expect(
      Buffer.compare(
        Buffer.from(walkRows[0]?.imports as Uint8Array),
        Buffer.from(encodeImports(walkImportsB)),
      ),
    ).toBe(0);
    expect(walkRows[0]?.recorded_at).toBe(1_000);

    const envRows = connA.all("SELECT imports, recorded_at FROM environment_walks");
    expect(envRows).toHaveLength(1);
    expect(
      Buffer.compare(
        Buffer.from(envRows[0]?.imports as Uint8Array),
        Buffer.from(encodeImports(envImportsB)),
      ),
    ).toBe(0);
    expect(envRows[0]?.recorded_at).toBe(1_000);
  });
});
