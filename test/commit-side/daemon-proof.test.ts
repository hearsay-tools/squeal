import { describe, expect, it } from "vitest";
import { proofWords } from "../../src/cli/proof-side-words.js";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { daemonListing } from "../../src/core/commit-side/daemon-store.js";
import { decide } from "../../src/core/commit-side/side.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { CommitSha, EpochMs, RelativePath, RevisionNumber } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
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
 * Spec 023 (card 3, row 023-100): scratch-store unit tests of `daemonFacts`
 * and `daemonListing` for proof's green side: setupCovers "every file" (B1),
 * terminal ask/budget (B2), open listing + closureNotStored, needs, and
 * post-wait reads (`waited: true`).
 */

const AT = COMMIT.slice(0, 9);
const WORDS = { commit: COMMIT };

function putClosure(store: Store, testFile: TestFileRef, paths: readonly RelativePath[], updatedBy = TREE_ID): void {
  store.testFiles.put({
    testFile,
    closure: { testFile, paths: [...paths], complete: false, method: "static imports plus declared inputs" },
    updatedAt: 100 as EpochMs,
    updatedBy,
  });
}

describe("daemonFacts proof green-side facts (row 023-100)", () => {
  it("B1: setupCovers 'every file' overrides a keyed row with a stored pass", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID);

      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ setup: { phase: "failed", text: "install: exit 1" } }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        stored: "any",
        waited: false,
      });

      const file = facts.file(TEST);
      expect(file.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(file.records).toHaveLength(1);
      const state = decide(facts.side, file);
      expect(state).toEqual({ state: "not run", why: { kind: "setup", text: "install: exit 1" } });
      expect(proofWords(state, WORDS)).toMatchObject({
        end: { end: "unknown", reason: `the commit daemon's setup at ${AT} failed: install: exit 1` },
        from: null,
        stored: false,
        runs: 0,
      });
    });
  });

  it("maps explicit SideSetup variants (budget, read failed, tree read failed, installing) under setupCovers", () => {
    const cases = [
      { setup: { phase: "unreached" as const, why: { kind: "budget" as const } }, reason: "not run (budget)" },
      {
        setup: { phase: "unreached" as const, why: { kind: "read failed" as const, detail: "eof" } },
        reason: `its commit daemon at ${AT}: eof`,
      },
      {
        setup: { phase: "unreached" as const, why: { kind: "tree read failed" as const, detail: "git boom" } },
        reason: `the commit's tree at ${AT}: git boom`,
      },
      { setup: { phase: "installing" as const }, reason: "not run (budget)" },
    ];
    for (const c of cases) {
      const facts = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked({ root: null, setup: null }),
        rows: [],
        inCommit: () => true,
        setup: c.setup,
        setupCovers: "every file",
        waited: false,
      });
      expect(proofWords(decide(facts.side, facts.file(TEST)), WORDS).end).toEqual({
        end: "unknown",
        reason: c.reason,
      });
    }
  });

  it("daemonListing captures Moment-2 rows, loads, closureNotStored, unkeyed, and records", () => {
    withScratchStore((store) => {
      const noClosure: TestFileRef = { project: "", path: "test/nc.test.ts" as RelativePath };
      const sharedClosure: TestFileRef = { project: "", path: "test/sc.test.ts" as RelativePath };
      putRow(store, TEST, KEY_A, "running");
      putClosure(store, TEST, ["src/a.ts" as RelativePath, TEST.path]);
      putPass(store, TEST, KEY_A, TREE_ID);
      putRow(store, OTHER, null);
      putRow(store, noClosure, KEY_B);
      putRow(store, sharedClosure, KEY_B);
      putRow(store, sharedClosure, KEY_B, null, OTHER_WT);
      putClosure(store, sharedClosure, ["src/s.ts" as RelativePath, sharedClosure.path], OTHER_WT);

      const named = new Set([TEST.path, OTHER.path, noClosure.path, sharedClosure.path]);
      const listing = daemonListing(store, TREE_ID, named);
      expect(listing.done).toBe(true);
      expect(listing.closureNotStored.has(testFileId(noClosure))).toBe(true);
      expect(listing.closureNotStored.has(testFileId(sharedClosure))).toBe(false);

      // Mutate store after Moment-2 capture: open facts stay fixed on Moment-2 snapshot.
      store.testFileKeys.remove(TREE_ID, [TEST]);

      const openFacts = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: listing.rows,
        inCommit: () => true,
        setupCovers: "every file",
        stored: "any",
        unkeyedAt: "open",
        closureNotStored: listing.closureNotStored,
        records: listing.records,
        needs: new Map([[testFileId(sharedClosure), "src/gen.ts" as RelativePath]]),
        waited: false,
      });

      expect(proofWords(decide(openFacts.side, openFacts.file(TEST)), WORDS)).toMatchObject({
        end: { end: "pass" },
        from: "store",
        stored: true,
        runs: 0,
      });
      expect(proofWords(decide(openFacts.side, openFacts.file(OTHER)), WORDS).end).toEqual({
        end: "unknown",
        reason: "its commit daemon could not key it (a runner call failed there)",
      });
      expect(proofWords(decide(openFacts.side, openFacts.file(noClosure)), WORDS).end).toEqual({
        end: "unknown",
        reason: "its closure at the commit is not stored for its key",
      });
      expect(proofWords(decide(openFacts.side, openFacts.file(sharedClosure)), WORDS).end).toEqual({
        end: "unknown",
        reason: "needs src/gen.ts",
      });
    });
  });

  it("open read (waited: false) ignores row.pending so a pending file stays no result", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, "running");
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        waited: false,
      });
      const file = facts.file(TEST);
      expect(file.pending).toBeUndefined();
      expect(file.rowPending).toBeUndefined();
      expect(decide(facts.side, file)).toEqual({ state: "no result", key: KEY_A });
      expect(proofWords(decide(facts.side, file), WORDS).end).toEqual({
        end: "unknown",
        reason: "not run (not needed)",
      });
    });
  });

  it("B2: waited read gathers rows and records beside terminalAsk/terminalBudget and decide orders terminal first", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID);

      const refused = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        wasListed: true,
        waited: true,
        terminalAsk: { why: "refused", text: "busy" },
      });
      const file = refused.file(TEST);
      expect(file.listing).toEqual({ kind: "keyed", key: KEY_A });
      expect(file.records).toHaveLength(1);
      expect(file.terminalAsk).toEqual({ why: "refused", text: "busy" });
      expect(proofWords(decide(refused.side, file), WORDS).end).toEqual({
        end: "unknown",
        reason: `its commit daemon at ${AT} took no run: busy`,
      });

      const budget = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        wasListed: true,
        waited: true,
        terminalBudget: true,
      });
      expect(proofWords(decide(budget.side, budget.file(TEST)), WORDS).end).toEqual({
        end: "unknown",
        reason: "not run (budget)",
      });
    });
  });

  it("waited read distinguishes kept no result, pending, non-queued ask, and wasListed without knownStates or unlisted", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A, null);
      writeRemoteSummary(store, TREE_ID, `agent37 ${DORMANT_TEXT}`);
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
      ]);

      // Queued ask with empty files: TEST gets kept no result (not projectSetup, not not-needed); OTHER gets no longer listed (not dormant).
      const queued = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [queuedAsk({ files: [] })], files: [] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        wasListed: true,
        waited: true,
      });
      expect(queued.side.unlisted).toBeUndefined();
      expect(queued.file(TEST).projectSetup).toBeUndefined();
      expect(queued.file(TEST).kept).toEqual({ kind: "no result", key: KEY_A });
      expect(proofWords(decide(queued.side, queued.file(TEST)), WORDS).end).toEqual({
        end: "unknown",
        reason: "its commit daemon kept no result for it",
      });
      expect(proofWords(decide(queued.side, queued.file(OTHER)), WORDS).end).toEqual({
        end: "unknown",
        reason: "its commit daemon no longer lists it",
      });

      // Waiting ask phase with no records: pending -> budget.
      const waiting = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [queuedAsk({ phase: "waiting", files: [] })], files: [] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        setupCovers: "every file",
        wasListed: true,
        waited: true,
      });
      expect(waiting.file(TEST).pending).toBe("queued");
      expect(proofWords(decide(waiting.side, waiting.file(TEST)), WORDS).end).toEqual({
        end: "unknown",
        reason: "not run (budget)",
      });
    });
  });
});
