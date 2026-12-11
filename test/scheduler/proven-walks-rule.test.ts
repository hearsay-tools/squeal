import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import {
  type ListFacts,
  listTrust,
  NO_WRITER_WALK,
  provenWalks,
  unprovenBy,
} from "../../src/core/scheduler/proven-walks.js";
import { storeClosures } from "../../src/core/scheduler/revision.js";
import type { WalkEntry } from "../../src/core/scheduler/stored-affected.js";
import { type ImportGraphWrite, writeImportGraph } from "../../src/core/store/import-edges.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { createRepo, openRepoStore } from "./repo.js";

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05): one rule proves a stored
 * closure list here, for a start's lookup hit and its miss alike: every path
 * the writing walk resolved an import to exists in this worktree. A listed
 * path no walk resolved (a candidate) and the default snapshot path may be
 * absent; a list naming an absent path whose writing walk is not stored is
 * not proven.
 */

const T: TestFileRef = { project: "", path: "test/t.test.ts" };
const SNAPSHOT = "test/__snapshots__/t.test.ts.snap";
const KEY = "k" as CheckKey;

/** The writer's walk: `T` resolved `../src/x` to `src/x.js`, and imports `src/h.ts`. */
const WALK: WalkEntry[] = [
  [T.path, ["src/h.ts"], ["src/x.js"]],
  ["src/h.ts", [], []],
  ["src/x.js", [], []],
];

const facts = (absent: readonly string[], walk: WalkEntry[] | undefined): ListFacts => ({
  absent: (path) => absent.includes(path),
  writerWalk: () => walk,
});

const LIST = [T.path, "src/h.ts", "src/x.js", "src/x.ts", "src/x.mjs", SNAPSHOT];

describe("the stored closure list's trust rule (row 011-487)", () => {
  const rows: {
    name: string;
    absent: string[];
    walk: WalkEntry[] | undefined;
    unproven: ReturnType<typeof unprovenBy>;
  }[] = [
    { name: "every listed path present", absent: [], walk: undefined, unproven: null },
    {
      name: "a resolved target absent",
      absent: ["src/x.js"],
      walk: WALK,
      unproven: "resolved-target-absent",
    },
    {
      name: "only candidates absent",
      absent: ["src/x.ts", "src/x.mjs"],
      walk: WALK,
      unproven: null,
    },
    {
      name: "only the default snapshot path absent",
      absent: [SNAPSHOT],
      walk: undefined,
      unproven: null,
    },
    {
      name: "a candidate absent, no stored walk",
      absent: ["src/x.ts"],
      walk: undefined,
      unproven: NO_WRITER_WALK,
    },
    {
      name: "an imported file of the walk absent",
      absent: ["src/h.ts"],
      walk: WALK,
      unproven: "resolved-target-absent",
    },
  ];

  for (const row of rows) {
    it(`${row.name}: ${row.unproven ?? "proven"}, as a hit and as a miss`, () => {
      const rule = facts(row.absent, row.walk);
      // A hit: the start asks the rule alone.
      expect(unprovenBy(T, LIST, rule)).toBe(row.unproven);
      // A miss: the rule, then a stored walk at the key it keyed.
      const miss = provenWalks(
        [{ ref: T, key: KEY }],
        () => true,
        () => LIST,
        (ref, list) => unprovenBy(ref, list, rule),
      );
      expect(miss.proven.length).toBe(row.unproven === null ? 1 : 0);
    });
  }

  it("a miss with a proven list still needs a walk at its key", () => {
    const rule = facts([], undefined);
    const miss = provenWalks(
      [{ ref: T, key: KEY }],
      () => false,
      () => LIST,
      (ref, list) => unprovenBy(ref, list, rule),
    );
    expect(miss.unproven.map((file) => file.ref)).toEqual([T]);
  });

  it("reads the writer's walk only for a list naming an absent path", () => {
    let reads = 0;
    const rule: ListFacts = {
      absent: () => false,
      writerWalk: () => {
        reads++;
        return WALK;
      },
    };
    expect(unprovenBy(T, LIST, rule)).toBeNull();
    expect(reads).toBe(0);
  });
});

/*
 * Row 011-489 (review 011-487-0.1.756 S1): the writing walk is the one
 * recorded with the list (`list-walks.ts`), and only while the shared row is
 * the write it was recorded with and the walk at its key is the one that
 * wrote it (review wave-151 B1, B2). A real store, written as `storeClosures`
 * writes; the rule reads absences on disk. `T` imports `src/h.ts`, both here;
 * the list also names `src/x.json`, absent here and no path of the walk (a
 * probe the runner listed).
 */
describe("the walk recorded with the stored list (row 011-489)", () => {
  const OWN_LIST = [T.path, "src/h.ts", "src/x.json", SNAPSHOT];
  const OWN_WALK = [
    { path: T.path, sha1: "t", static: ["src/h.ts"], dynamic: [] },
    { path: "src/h.ts", sha1: "h", static: [], dynamic: [] },
  ];
  /** Another walk giving the same list: `T` reached `src/h.ts` by `import()`. */
  const OTHER_WALK = [
    { path: T.path, sha1: "t", static: [], dynamic: ["src/h.ts"] },
    { path: "src/h.ts", sha1: "h", static: [], dynamic: [] },
  ];

  /** A store and a worktree holding `T` and `src/h.ts`. */
  function storeHere() {
    const repo = createRepo();
    for (const path of [T.path, "src/h.ts"]) {
      mkdirSync(dirname(join(repo.main, path)), { recursive: true });
      writeFileSync(join(repo.main, path), "export {};\n");
    }
    const store = openRepoStore(repo.commonDir);
    const conn = connectionOf(store);
    /** `storeClosures` of `list` at `key`, with `walk` or (`null`) none, by `by` at `at`. */
    const store_ = (
      key: string,
      list: readonly string[],
      walk: readonly unknown[] | null,
      at = 1,
      by = "w",
    ) => {
      const closure = assembleClosure({ testFile: T, paths: list as RelativePath[] }, []);
      const context = {
        store,
        worktreeId: by,
        now: () => at,
        keys: {
          index: { closure: () => closure, key: () => key, environment: () => "env" },
          keptClosure: () => undefined,
        },
      };
      const imports = walk === null ? {} : { imports: walk };
      storeClosures(context as never, [T], {
        closures: [{ testFile: T, paths: closure.paths, ...imports } as never],
      });
    };
    /** A walk of `T` at `key` with no list write (`import-rewalk.ts`). */
    const walkOnly = (key: string) =>
      conn.transaction(() =>
        writeImportGraph(conn, {
          now: 1,
          walks: [
            {
              testFile: T,
              key: key as CheckKey,
              environment: "env" as never,
              imports: OWN_WALK as never,
            },
          ],
          environments: [],
        } satisfies ImportGraphWrite),
      );
    const stored = () => store.testFiles.get(T)?.closure.paths ?? [];
    const trust = (list: readonly string[] = stored()) =>
      listTrust({
        root: repo.main,
        keys: { cache: { hashOf: () => undefined }, startTouched: () => new Set() },
        store,
      } as never)(
        T,
        list as RelativePath[],
      );
    return { store, conn, write: store_, walkOnly, stored, trust };
  }

  it("a list written with its walk is proven by that walk", () => {
    const { write, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    expect(trust()).toBeNull();
  });

  it("an earlier release's list write (no record) is refused", () => {
    const { store, trust } = storeHere();
    const closure = assembleClosure({ testFile: T, paths: OWN_LIST as RelativePath[] }, []);
    store.testFiles.put({ testFile: T, closure, updatedAt: 1 as never, updatedBy: "w" as never });
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("a list rewritten since without a walk, other contents, is refused", () => {
    const { write, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    write("k2", [...OWN_LIST, "src/y.ts"], null, 2);
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("review wave-151 B1: an equal list rewritten without a walk is refused", () => {
    const { conn, write, stored, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    const before = stored();
    write("k1", OWN_LIST, null, 2);
    expect(stored()).toEqual(before);
    expect(conn.all("SELECT key FROM test_file_list_walks")).toEqual([]);
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("review wave-151 B1: an equal list rewritten by an earlier release is refused", () => {
    const { store, write, stored, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    const before = stored();
    // An earlier release's `storeClosures`: the same row, written by another worktree, no record.
    const closure = assembleClosure({ testFile: T, paths: OWN_LIST as RelativePath[] }, []);
    store.testFiles.put({ testFile: T, closure, updatedAt: 2 as never, updatedBy: "old" as never });
    expect(stored()).toEqual(before);
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("review wave-151 B2: a second walk at the same key does not prove the list it wrote", () => {
    const { conn, write, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    write("k1", OWN_LIST, OTHER_WALK, 2);
    // The key keeps its first walk; the record names the second.
    expect(conn.all("SELECT key FROM test_file_imports").length).toBe(1);
    expect(trust()).toBe(NO_WRITER_WALK);
    // The same walk again at the same key is the walk that wrote it.
    write("k1", OWN_LIST, OWN_WALK, 3);
    expect(trust()).toBeNull();
  });

  it("a recorded walk pruned away is refused; the recorded one is kept while the list names it", () => {
    const { conn, write, walkOnly, trust } = storeHere();
    write("k1", OWN_LIST, OWN_WALK);
    // A later walk of T with no list write (`import-rewalk.ts`): no worktree holds k1.
    walkOnly("k2");
    const walks = conn.all("SELECT key FROM test_file_imports WHERE path = ? ORDER BY key", T.path);
    expect(walks.map((row) => row.key)).toEqual(["k1", "k2"]);
    expect(trust()).toBeNull();
    conn.run("DELETE FROM test_file_imports WHERE key = 'k1'");
    expect(trust()).toBe(NO_WRITER_WALK);
  });
});
