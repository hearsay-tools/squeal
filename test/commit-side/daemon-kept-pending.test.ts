import { describe, expect, it } from "vitest";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { decide } from "../../src/core/commit-side/side.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import type {
  CommitSha,
  EpochMs,
  RelativePath,
  RevisionNumber,
} from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import {
  baseAsked,
  COMMIT,
  KEY_A,
  KEY_B,
  OTHER,
  putRow,
  queuedAsk,
  rowsOf,
  TEST,
  TREE_ID,
  withScratchStore,
} from "./daemon-kit.js";

/*
 * Spec 023 (card 3, row 023-98): `daemonFacts` pending, selection, closure,
 * project-setup failure and kept-no-result unit tests over a scratch store.
 */

describe("daemonFacts pending, selection and kept reasons (row 023-98)", () => {
  it("gathers pending from asked.pending for queued files and from row.pending otherwise", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, "running");
      putRow(store, OTHER, KEY_B, "running");

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          files: [TEST],
          pending: new Set([testFileId(TEST), testFileId(OTHER)]),
        }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });

      // Queued file in asked.pending reads "queued" before row.pending.
      expect(facts.file(TEST).pending).toBe("queued");
      expect(facts.file(TEST).rowPending).toBe("running");
      expect(decide(facts.side, facts.file(TEST))).toEqual({
        state: "pending",
        key: KEY_A,
        phase: "queued",
      });

      // Unqueued file ignores asked.pending and keeps early rowPending.
      expect(facts.file(OTHER).pending).toBeUndefined();
      expect(facts.file(OTHER).rowPending).toBe("running");
      expect(decide(facts.side, facts.file(OTHER))).toEqual({
        state: "pending",
        key: KEY_B,
        phase: "running",
      });
    });
  });

  it("gathers selection flag and per-file closure completeness", () => {
    withScratchStore((store) => {
      const third: TestFileRef = { project: "node", path: "test/c.test.ts" as RelativePath };
      const fourth: TestFileRef = { project: "node", path: "test/d.test.ts" as RelativePath };
      putRow(store, TEST, KEY_A);
      putRow(store, OTHER, KEY_B);
      putRow(store, third, "key-c");
      putRow(store, fourth, "key-d");

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          asks: [queuedAsk()],
          files: [TEST],
          incomplete: { node: [third.path] },
        }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        selection: true,
      });

      expect(facts.side.selection).toBe(true);
      expect(decide(facts.side, facts.file(TEST))).toEqual({ state: "no result", key: KEY_A });
      expect(decide(facts.side, facts.file(OTHER))).toEqual({
        state: "not selected",
        key: KEY_B,
        closure: "unchecked",
      });
      expect(decide(facts.side, facts.file(third))).toEqual({
        state: "not selected",
        key: "key-c",
        closure: "incomplete",
      });
      expect(decide(facts.side, facts.file(fourth))).toEqual({
        state: "not selected",
        key: "key-d",
        closure: "complete",
      });

      // Without a queued ask, selection is false even when input.selection is true.
      const waiting = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [queuedAsk({ phase: "selecting" })] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        selection: true,
      });
      expect(waiting.side.selection).toBe(false);
      expect(decide(waiting.side, waiting.file(OTHER))).toEqual({ state: "no result", key: KEY_B });
    });
  });

  it("gathers projectSetup and kept only for queued files, without dropping facts under pending", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, "running");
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
        {
          worktreeId: TREE_ID,
          check: { kind: "file", project: "", testPath: OTHER.path },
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

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ files: [TEST], groupOf: () => "unit" }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });

      // Queued file carries pending, projectSetup and kept together; decide picks pending first.
      const testFile = facts.file(TEST);
      expect(testFile.pending).toBe("running");
      expect(testFile.projectSetup).toEqual({ group: "unit", text: "db down" });
      expect(testFile.kept).toEqual({ kind: "summary", summary: "worker exited 1" });
      expect(decide(facts.side, testFile)).toEqual({
        state: "pending",
        key: KEY_A,
        phase: "running",
      });

      // Unqueued file does not gather projectSetup or kept.
      const otherFile = facts.file(OTHER);
      expect(otherFile.projectSetup).toBeUndefined();
      expect(otherFile.kept).toBeUndefined();
      expect(decide(facts.side, otherFile)).toEqual({ state: "no result", key: KEY_B });
    });
  });
});
