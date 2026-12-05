import { describe, expect, it } from "vitest";
import {
  type ListFacts,
  NO_WRITER_WALK,
  provenWalks,
  unprovenBy,
} from "../../src/core/scheduler/proven-walks.js";
import type { WalkEntry } from "../../src/core/scheduler/stored-affected.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";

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
