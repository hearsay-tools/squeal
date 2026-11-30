import { describe, expect, it } from "vitest";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { decide } from "../../src/core/commit-side/side.js";
import type { CommitSha, EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import {
  baseAsked,
  COMMIT,
  KEY_A,
  KEY_B,
  OTHER,
  putPass,
  putRow,
  queuedAsk,
  rowsOf,
  TEST,
  TREE_ID,
  withScratchStore,
} from "./daemon-kit.js";

/*
 * Spec 023 (card 3, row 023-98, review 0.1.685 B1): `daemonFacts` tests over
 * two distinct row snapshots (early `input.rows` vs late store rows): key
 * movement, row removal, `otherKey` and early `rowPending` vs late `pending`.
 */

describe("daemonFacts two-snapshot evidence (023-98 B1)", () => {
  it("uses early rows for listing and records while still gathering otherKey from the later store snapshot", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID, 100);
      putPass(store, TEST, KEY_B, TREE_ID, 200);
      const earlyRows = rowsOf(store);

      // Move row A -> B in the store after early capture.
      putRow(store, TEST, KEY_B);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        rows: earlyRows,
        inCommit: () => true,
      });

      const file = facts.file(TEST);
      expect(file.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(file.records?.map((r) => r.record.key)).toEqual([KEY_A]);
      // Adapter gathers otherKey without suppressing it; decide keeps the readable result at KEY_A.
      expect(file.otherKey).toEqual({ stored: KEY_B, asked: KEY_A });
      expect(decide(facts.side, file)).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
        ranHere: true,
      });
    });
  });

  it("gathers otherKey only for queued files when the later key has stored results", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_A);
      putPass(store, TEST, KEY_B, TREE_ID);
      putPass(store, OTHER, KEY_B, TREE_ID);
      const earlyRows = rowsOf(store);

      // Both rows move to KEY_B after early capture; only TEST is queued.
      putRow(store, TEST, KEY_B);
      putRow(store, OTHER, KEY_B);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        rows: earlyRows,
        inCommit: () => true,
      });

      const queuedFile = facts.file(TEST);
      expect(queuedFile.otherKey).toEqual({ stored: KEY_B, asked: KEY_A });
      expect(decide(facts.side, queuedFile)).toEqual({
        state: "not determined",
        why: { kind: "other key", stored: KEY_B, asked: KEY_A },
      });

      const unqueuedFile = facts.file(OTHER);
      expect(unqueuedFile.otherKey).toBeUndefined();
      expect(decide(facts.side, unqueuedFile)).toEqual({ state: "no result", key: KEY_A });
    });
  });

  it("keeps the early row and its stored result when the row is removed before the later snapshot", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID);
      const earlyRows = rowsOf(store);

      store.testFileKeys.remove(TREE_ID, [TEST]);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        rows: earlyRows,
        inCommit: () => true,
      });

      const file = facts.file(TEST);
      expect(file.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(file.otherKey).toBeUndefined();
      expect(decide(facts.side, file)).toMatchObject({
        state: "result",
        key: KEY_A,
        byTree: true,
        ranHere: true,
      });
    });
  });

  it("separates later pending from early rowPending across snapshot changes (e, f, g, h)", () => {
    withScratchStore((store) => {
      // (e) early not pending, later pending (queued)
      putRow(store, TEST, KEY_A, null);
      const earlyNotPending = rowsOf(store);
      putRow(store, TEST, KEY_A, "running");

      const latePendingFacts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST] }),
        treeId: TREE_ID,
        rows: earlyNotPending,
        inCommit: () => true,
      });
      expect(latePendingFacts.file(TEST).pending).toBe("running");
      expect(latePendingFacts.file(TEST).rowPending).toBeUndefined();
      expect(decide(latePendingFacts.side, latePendingFacts.file(TEST))).toEqual({
        state: "pending",
        key: KEY_A,
        phase: "running",
      });

      // (f, g, h) early pending, later cleared
      putRow(store, TEST, KEY_A, "running");
      putRow(store, OTHER, KEY_B, "running");
      const earlyPending = rowsOf(store);
      putRow(store, TEST, KEY_A, null);
      putRow(store, OTHER, KEY_B, null);
      store.knownStates.upsertMany([
        {
          worktreeId: TREE_ID,
          check: { kind: "setup", project: "", testPath: "" },
          outcome: "fail",
          validity: "current",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: COMMIT as CommitSha,
          origin: null,
          durationMs: 10 as EpochMs,
          location: null,
          summary: "db down",
          fingerprint: null,
        },
        {
          worktreeId: TREE_ID,
          check: { kind: "file", project: "", testPath: TEST.path },
          outcome: "unknown",
          validity: "unknown",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: COMMIT as CommitSha,
          origin: null,
          durationMs: null,
          location: null,
          summary: "worker exited 1",
          fingerprint: null,
        },
      ]);

      const clearedFacts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [queuedAsk()], files: [TEST], groupOf: () => "tests" }),
        treeId: TREE_ID,
        rows: earlyPending,
        inCommit: () => true,
        selection: true,
      });

      const queuedFile = clearedFacts.file(TEST);
      expect(queuedFile.pending).toBeUndefined();
      expect(queuedFile.rowPending).toBe("running");
      expect(queuedFile.projectSetup).toEqual({ group: "tests", text: "db down" });
      expect(queuedFile.kept).toEqual({ kind: "summary", summary: "worker exited 1" });
      expect(decide(clearedFacts.side, queuedFile)).toEqual({
        state: "not run",
        why: { kind: "setup", text: "db down", group: "tests" },
      });

      const unqueuedFile = clearedFacts.file(OTHER);
      expect(unqueuedFile.pending).toBeUndefined();
      expect(unqueuedFile.rowPending).toBe("running");
      expect(decide(clearedFacts.side, unqueuedFile)).toEqual({
        state: "pending",
        key: KEY_B,
        phase: "running",
      });
    });
  });
});
