import { describe, expect, it } from "vitest";
import { exportImports, listImports } from "../../src/core/store/imports.js";
import { connectionOf } from "../../src/core/store/store.js";
import { IMPORT_IDENTITIES } from "../../src/core/store/transfer-identities.js";
import { importRekeys, REKEYED_IMPORTS } from "../../src/core/store/transfer-rekeys.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import { importIdOf } from "../../src/core/types/state.js";
import type { Store } from "../../src/core/types/store.js";
import {
  A,
  B,
  both,
  CURRENT,
  current,
  EXTRAS,
  importAs,
  keyed,
  LIST,
  oldCurrent,
  rekeyOf,
  store,
} from "./import-compat-store.js";

/*
 * Row 018-79 repair R3 (review 0.1.754-r2, B1): an `import_files` row, once
 * written, never changes its key, environment or list. Two worktrees in one
 * environment take one import id for an export; when their successful
 * re-keys land a file at two destinations, the second goes under another
 * identity of the import, with its own `imports` and `import_files` rows, so
 * a 0.1.753 status reader reads each worktree's adopted pass current. B's
 * list holds every exported input and one path more.
 */

const LARGER = [EXTRAS[0] as string, ...LIST];

/** Both readers read `worktreeId`'s file current at its own re-key. */
function readsCurrent(s: Store, worktreeId: WorktreeId): void {
  const { old, now } = both(s, worktreeId, keyed(s, worktreeId, rekeyOf(s, worktreeId)));
  expect(oldCurrent(old), `0.1.753 reads ${worktreeId} current`).toBe(1);
  expect(current(now)).toEqual([CURRENT]);
}

/** The import ids the store's results carry, one per destination. */
function resultIds(s: Store): string[] {
  return connectionOf(s)
    .all("SELECT DISTINCT worktree_id FROM results ORDER BY worktree_id")
    .map((row) => importIdOf(String(row.worktree_id)) ?? "");
}

describe("two worktrees re-key one import to two destinations (018-79 R3, review 0.1.754-r2 B1)", () => {
  it("reads both A's and B's adopted passes current when A imports first", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, B, LARGER);
    expect(rekeyOf(s, A)).not.toBe(rekeyOf(s, B));
    readsCurrent(s, A);
    readsCurrent(s, B);
    expect(listImports(s)).toHaveLength(2);
    expect(resultIds(s)).toHaveLength(2);
  });

  it("reads both current when B imports first", () => {
    const s = store();
    importAs(s, B, LARGER);
    importAs(s, A, LIST);
    readsCurrent(s, A);
    readsCurrent(s, B);
  });

  it("keeps B current in the old reader after A's list changes, and reuses A's first identity when it returns", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, B, LARGER);
    importAs(s, A, [EXTRAS[1] as string, ...LIST], 20);
    readsCurrent(s, A);
    readsCurrent(s, B);
    expect(listImports(s)).toHaveLength(3);
    importAs(s, A, LIST, 30);
    readsCurrent(s, A);
    readsCurrent(s, B);
    expect(listImports(s)).toHaveLength(3);
  });

  it("adds no identity when A imports the same export again over the same list", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, B, LARGER);
    const before = listImports(s).map((i) => i.id);
    importAs(s, A, LIST, 20);
    importAs(s, B, LARGER, 30);
    expect(listImports(s).map((i) => i.id)).toEqual(before);
    readsCurrent(s, A);
    readsCurrent(s, B);
  });

  it("stops at IMPORT_IDENTITIES destinations: past them the file is refused for its list and runs here", () => {
    const s = store();
    for (let i = 0; i < IMPORT_IDENTITIES; i++) {
      importAs(s, A, [EXTRAS[i] as string, ...LIST], 10 + i);
      expect(importRekeys(s, A, "imp")).toMatchObject([{ refused: null }]);
    }
    expect(listImports(s)).toHaveLength(IMPORT_IDENTITIES);
    importAs(s, A, [EXTRAS[IMPORT_IDENTITIES] as string, ...LIST], 50);
    expect(importRekeys(s, A, "imp")).toMatchObject([{ refused: "list", key: null }]);
    expect(listImports(s)).toHaveLength(IMPORT_IDENTITIES);
    expect(resultIds(s)).toHaveLength(IMPORT_IDENTITIES);
    // An earlier destination is still served from its identity.
    importAs(s, A, [EXTRAS[2] as string, ...LIST], 60);
    readsCurrent(s, A);
  });

  it("reads an import's identities as that import where this release lists and prunes imports", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, A, LIST, 11, "imp-1");
    importAs(s, A, LIST, 12, "imp-2");
    importAs(s, B, LARGER, 13);
    expect(listImports(s)).toHaveLength(4);
    expect(exportImports(s).map((i) => i.id)).toEqual(["imp-2", "imp-1", "imp"]);
    // A's re-keys of its newest REKEYED_IMPORTS imports stay: B's identity of `imp` is not one.
    importAs(s, A, LIST, 14, "imp-3");
    expect(new Set(importRekeys(s, A).map((r) => r.importId))).toEqual(
      new Set(["imp", "imp-1", "imp-2", "imp-3"].slice(-REKEYED_IMPORTS)),
    );
  });

  it("reads C, which made no re-key of its own, current at B's destination in both readers", () => {
    const C = "cccccccccccccccc";
    const s = store([A, B, C]);
    importAs(s, A, LIST);
    importAs(s, B, LARGER);
    const { old, now } = both(s, C, keyed(s, C, rekeyOf(s, B)));
    expect(importRekeys(s, C)).toEqual([]);
    expect(oldCurrent(old)).toBe(1);
    expect(current(now)).toEqual([CURRENT]);
  });
});
