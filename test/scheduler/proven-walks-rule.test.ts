import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  type ListFacts,
  listTrust,
  NO_WRITER_WALK,
  provenWalks,
  unprovenBy,
} from "../../src/core/scheduler/proven-walks.js";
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
 * recorded with the list (`list-walks.ts`), and only while the stored list is
 * the one it wrote. A real store; the rule reads absences on disk. `T`
 * imports `src/h.ts`, both here; the list also names `src/x.json`, absent
 * here and no path of the walk (a probe the runner listed).
 */
describe("the walk recorded with the stored list (row 011-489)", () => {
  const OWN_LIST = [T.path, "src/h.ts", "src/x.json", SNAPSHOT];
  const OWN_WALK = [
    { path: T.path, sha1: "t", static: ["src/h.ts"], dynamic: [] },
    { path: "src/h.ts", sha1: "h", static: [], dynamic: [] },
  ];

  /** A store and a worktree holding `T` and `src/h.ts`; `write` as a daemon's transaction. */
  function storeHere() {
    const repo = createRepo();
    for (const path of [T.path, "src/h.ts"]) {
      mkdirSync(dirname(join(repo.main, path)), { recursive: true });
      writeFileSync(join(repo.main, path), "export {};\n");
    }
    const store = openRepoStore(repo.commonDir);
    const conn = connectionOf(store);
    const write = (key: string, lists: readonly (readonly string[])[]) =>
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
          lists: lists.map((paths) => ({
            testFile: T,
            key: key as CheckKey,
            paths: paths as RelativePath[],
          })),
        } satisfies ImportGraphWrite),
      );
    const trust = (list: readonly string[]) =>
      listTrust({ root: repo.main, keys: { cache: { hashOf: () => undefined } }, store } as never)(
        T,
        list as RelativePath[],
      );
    return { conn, write, trust };
  }

  it("a list written with its walk is proven by that walk", () => {
    const { write, trust } = storeHere();
    write("k1", [OWN_LIST]);
    expect(trust(OWN_LIST)).toBeNull();
  });

  it("an earlier release's list write (no row) is refused", () => {
    const { write, trust } = storeHere();
    write("k1", []);
    expect(trust(OWN_LIST)).toBe(NO_WRITER_WALK);
  });

  it("a list rewritten since without its walk (another hash) is refused", () => {
    const { write, trust } = storeHere();
    write("k1", [OWN_LIST]);
    expect(trust([...OWN_LIST, "src/y.ts"].sort())).toBe(NO_WRITER_WALK);
  });

  it("a recorded walk pruned away is refused; the recorded one is kept while the list names it", () => {
    const { conn, write, trust } = storeHere();
    write("k1", [OWN_LIST]);
    // A later walk of T with no list write (`import-rewalk.ts`): no worktree holds k1.
    write("k2", []);
    const walks = conn.all("SELECT key FROM test_file_imports WHERE path = ? ORDER BY key", T.path);
    expect(walks.map((row) => row.key)).toEqual(["k1", "k2"]);
    expect(trust(OWN_LIST)).toBeNull();
    conn.run("DELETE FROM test_file_imports WHERE key = 'k1'");
    expect(trust(OWN_LIST)).toBe(NO_WRITER_WALK);
  });
});
