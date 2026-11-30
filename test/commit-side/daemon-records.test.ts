import { describe, expect, it } from "vitest";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { decide } from "../../src/core/commit-side/side.js";
import { worktreeIdOfRealPath } from "../../src/core/fs/git-layout.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import {
  baseAsked,
  COMMIT,
  KEY_A,
  KEY_B,
  OTHER,
  OTHER_WT,
  putPass,
  putRow,
  queuedAsk,
  rowsOf,
  TEST,
  TREE_ID,
  withScratchStore,
} from "./daemon-kit.js";

/*
 * Spec 023 (card 3, row 023-98): `daemonFacts` stored-record, writer-origin,
 * worktree-id derivation and folder-reader (`ownOnly`) unit tests over a
 * scratch store.
 */

describe("daemonFacts records and ownOnly (row 023-98)", () => {
  it("gathers records at a keyed row and marks records written by the commit worktree", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putPass(store, TEST, KEY_A, TREE_ID, 200, "first");
      putPass(store, TEST, KEY_A, OTHER_WT, 100, "second");
      putPass(store, OTHER, KEY_B, OTHER_WT, 150);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        selection: false,
      });

      const testFile = facts.file(TEST);
      expect(testFile.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(testFile.records?.map((r) => r.byTree).sort()).toEqual([false, true]);
      expect(decide(facts.side, testFile)).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
        ranHere: true,
      });

      const otherFile = facts.file(OTHER);
      expect(otherFile.records?.map((r) => r.byTree)).toEqual([false]);
      expect(decide(facts.side, otherFile)).toMatchObject({
        state: "result",
        key: KEY_B,
        byTree: false,
        ranHere: false,
      });
    });
  });

  it("derives treeId from asked.root when treeId is omitted", () => {
    withScratchStore((store) => {
      const root = "/tmp/squeal-missing-commit-wt-for-test" as AbsolutePath;
      const derived = worktreeIdOfRealPath(root);
      putRow(store, TEST, KEY_A, null, derived);
      putPass(store, TEST, KEY_A, derived);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ root }),
        rows: rowsOf(store, derived),
        inCommit: () => true,
      });
      expect(decide(facts.side, facts.file(TEST))).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
      });
    });
  });

  it("gathers ownOnly folder-reader facts so foreign-only records are not comparable and own records pass", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putPass(store, TEST, KEY_A, OTHER_WT);
      putPass(store, OTHER, KEY_B, OTHER_WT, 100, "first");
      putPass(store, OTHER, KEY_B, TREE_ID, 200, "second");

      const ask = queuedAsk({
        ownOnly: [
          { ref: TEST, reason: "needs fixtures/: other worktree" },
          { ref: OTHER, reason: "needs fixtures/: other worktree" },
        ],
      });
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [ask] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });

      expect(facts.file(TEST).ownOnly).toBe("needs fixtures/: other worktree");
      expect(decide(facts.side, facts.file(TEST))).toEqual({
        state: "not comparable",
        why: { kind: "own only", text: "needs fixtures/: other worktree" },
      });
      expect(decide(facts.side, facts.file(OTHER))).toMatchObject({
        state: "result",
        key: KEY_B,
        byTree: true,
      });
    });
  });
});
