import { describe, expect, it } from "vitest";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import {
  A,
  B,
  both,
  CURRENT,
  current,
  exportedKey,
  importAs,
  keyed,
  LIST,
  oldCurrent,
  rekeyOf,
  store,
  TEST,
} from "./import-compat-store.js";

/*
 * Row 018-79 repair R1 (review 0.1.754 B1): worktrees of one clone share a
 * store, and a 0.1.753 daemon among them reads `import_files` as the key,
 * environment and list the importing worktree stored its results at. The
 * candidate wrote the export's own there, so 0.1.753 read an adopted pass
 * as "environment differs" whenever D10 had let it re-key. Here the
 * 0.1.753 reader (`fixtures/imports-0.1.753.ts`) and this release's read one
 * store: the import re-keyed across a D10-tolerated difference (CI rejects
 * focused tests, the worktrees allow them), then a second worktree whose
 * list lacks an exported input imports the same export, before or after.
 */

describe("a 0.1.753 status reader sharing the store (018-79 R1, review 0.1.754 B1)", () => {
  it("reads a file re-keyed across a D10-tolerated difference current, as its own import", () => {
    const s = store();
    importAs(s, A, LIST);
    const key = rekeyOf(s, A);
    expect(key).not.toBe(exportedKey);
    const { old, now } = both(s, A, keyed(s, A, key));
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
    expect(old[0]?.environmentDifferences).toEqual([]);
  });

  it("still reads A's file current when B, its list lacking an exported input, imports after A", () => {
    const s = store();
    importAs(s, A, LIST);
    importAs(s, B, [TEST]);
    expect(importRekeys(s, B, "imp")).toMatchObject([{ refused: "list" }]);
    const { old, now } = both(s, A, keyed(s, A, rekeyOf(s, A)));
    // B's results at the exported key went under a further identity (R3), which 0.1.753 lists.
    expect(oldCurrent(old)).toBe(1);
    expect(current(now)).toEqual([CURRENT]);
    // B reads its own refusal: the list differs, never the environment.
    const ofB = both(s, B, keyed(s, B, "k-b"));
    expect(current(ofB.now)).toEqual([
      { currentFiles: 0, notCurrent: expect.objectContaining({ environment: 0, closure: 1 }) },
    ]);
  });

  it("reads A's file current when B imported first", () => {
    const s = store();
    importAs(s, B, [TEST]);
    importAs(s, A, LIST);
    const { old, now } = both(s, A, keyed(s, A, rekeyOf(s, A)));
    expect(oldCurrent(old)).toBe(1);
    expect(current(now)).toEqual([CURRENT]);
  });

  it("reads B, which made no re-key of its own, current at A's re-key when B keys the file there", () => {
    const s = store();
    importAs(s, A, LIST);
    // B's list equals A's, so its daemon keys the file where A's re-key put the results.
    const { old, now } = both(s, B, keyed(s, B, rekeyOf(s, A)));
    expect(importRekeys(s, B)).toEqual([]);
    expect(current(old)).toEqual([CURRENT]);
    expect(current(now)).toEqual([CURRENT]);
  });
});
