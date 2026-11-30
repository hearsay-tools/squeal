import { describe, expect, it } from "vitest";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { type CommitSideOutage, decide } from "../../src/core/commit-side/side.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, EpochMs, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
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
 * Spec 023 (card 3, row 023-98): `daemonFacts` listing, setup, unlisted-reason
 * and rule-precedence (O1, O2) unit tests over a scratch store.
 */

describe("daemonFacts listing, setup and order (row 023-98)", () => {
  it("gathers an unkeyed row (key: null) as not determined, unkeyed", () => {
    withScratchStore((store) => {
      putRow(store, TEST, null);
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        selection: false,
      });
      const file = facts.file(TEST);
      expect(file.listing).toEqual({ kind: "unkeyed", at: "read" });
      expect(decide(facts.side, file)).toEqual({
        state: "not determined",
        why: { kind: "unkeyed", at: "read" },
      });
    });
  });

  it("maps every CommitSetup phase and unreached problems onto side.setup", () => {
    withScratchStore((store) => {
      const changed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({
          setup: { phase: "changed", path: "src/a.ts" as RelativePath, by: "install" },
        }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });
      expect(changed.side.setup).toEqual({
        phase: "changed",
        changed: { path: "src/a.ts", by: "install" },
      });
      expect(decide(changed.side, changed.file(TEST))).toEqual({
        state: "not comparable",
        why: { kind: "changed", changed: { path: "src/a.ts", by: "install" }, condition: false },
      });

      for (const phase of ["install", "starting"] as const) {
        const installing = daemonFacts(store, {
          commit: COMMIT,
          asked: baseAsked({ setup: { phase } }),
          treeId: TREE_ID,
          rows: rowsOf(store),
          inCommit: () => true,
        });
        expect(installing.side.setup).toEqual({ phase: "installing" });
        expect(decide(installing.side, installing.file(TEST))).toEqual({
          state: "pending",
          key: "",
          phase: "setting up",
        });
      }

      const failed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ setup: { phase: "failed", text: "install: exit 1" } }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });
      expect(failed.side.setup).toEqual({ phase: "failed", text: "install: exit 1" });
      expect(decide(failed.side, failed.file(TEST))).toEqual({
        state: "not run",
        why: { kind: "setup", text: "install: exit 1" },
      });

      const problem = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked({ root: null, setup: null, problems: ["daemon busy"], late: true }),
        rows: [],
        inCommit: () => true,
      });
      expect(problem.side.setup).toEqual({
        phase: "unreached",
        why: { kind: "problem", text: "daemon busy", late: true },
      });
      expect(decide(problem.side, problem.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "unreached", why: { kind: "problem", text: "daemon busy", late: true } },
      });

      const none = daemonFacts(null, {
        commit: COMMIT,
        asked: baseAsked({ root: null, setup: null, problems: [] }),
        rows: [],
        inCommit: () => true,
      });
      expect(none.side.setup).toEqual({ phase: "unreached", why: { kind: "none" } });
      expect(decide(none.side, none.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "unreached", why: { kind: "none" } },
      });
    });
  });

  it("gathers unlisted reasons as data (openFailed, dormant, lease wait, outage) and clears once listingDone", () => {
    withScratchStore((store) => {
      // 1. openFailed
      const opened = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ openFailed: "vitest crashed" }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });
      expect(opened.side.unlisted).toEqual({ kind: "open failed", detail: "vitest crashed" });
      expect(decide(opened.side, opened.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "listing incomplete", why: { kind: "open failed", detail: "vitest crashed" } },
      });

      // 2. dormant remote (plain and lease wait)
      writeRemoteSummary(store, TREE_ID, `agent37 ${DORMANT_TEXT}`);
      const dormant = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });
      expect(dormant.side.unlisted).toEqual({ kind: "dormant", pools: null });

      writeRemoteSummary(store, TREE_ID, "agent37 dormant: waiting for lease: pool-a");
      const leaseWait = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });
      expect(leaseWait.side.unlisted).toEqual({ kind: "dormant", pools: "pool-a" });

      // 3. remote outage through outageOf, carrying the daemon's worktree root
      const wtRoot = "/tmp/commit-wt-dir" as AbsolutePath;
      store.worktrees.upsert({
        id: TREE_ID,
        root: wtRoot,
        commonDir: "/tmp/repo/.git" as AbsolutePath,
        isMain: false,
        registeredAt: 100 as EpochMs,
        daemon: null,
      });
      writeRemoteSummary(store, TREE_ID, "command cmd:lan-1: refused (slow disk)");
      const outage: CommitSideOutage = {
        remote: "cmd:lan-1",
        state: "refused",
        reason: "slow disk",
        since: null,
      };
      const withOutage = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked(),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        outageOf: () => outage,
      });
      expect(withOutage.side.unlisted).toEqual({ kind: "outage", outage, root: wtRoot });

      // 4. absent file beats incomplete listing when setup is ready
      expect(
        decide(withOutage.side, {
          ...withOutage.file(TEST),
          inCommit: false,
        }),
      ).toEqual({ state: "absent", detail: null });

      // 5. Once listing completed (a row exists), unlisted is cleared.
      putRow(store, OTHER, KEY_B);
      const listed = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ openFailed: "stale" }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
        outageOf: () => outage,
      });
      expect(listed.side.unlisted).toBeUndefined();
      expect(decide(listed.side, listed.file(TEST))).toEqual({
        state: "not determined",
        why: { kind: "no runner lists it", source: "daemon" },
      });
    });
  });

  it("O1: a file with a row keeps its result or unkeyed state under failed, installing or unreached setup", () => {
    withScratchStore((store) => {
      putRow(store, TEST, KEY_A);
      putPass(store, TEST, KEY_A, TREE_ID);
      const unkeyed: TestFileRef = { project: "", path: "test/u.test.ts" as RelativePath };
      putRow(store, unkeyed, null);

      const setups = [
        {
          label: "failed",
          asked: baseAsked({ setup: { phase: "failed", text: "install: exit 1" } }),
          unlistedState: { state: "not run", why: { kind: "setup", text: "install: exit 1" } },
        },
        {
          label: "installing",
          asked: baseAsked({ setup: { phase: "install" } }),
          unlistedState: { state: "pending", key: "", phase: "setting up" },
        },
        {
          label: "unreached",
          asked: baseAsked({ setup: null, problems: ["commit daemon busy"] }),
          unlistedState: {
            state: "not determined",
            why: { kind: "unreached", why: { kind: "problem", text: "commit daemon busy" } },
          },
        },
      ] as const;

      for (const { asked, unlistedState } of setups) {
        const facts = daemonFacts(store, {
          commit: COMMIT,
          asked,
          treeId: TREE_ID,
          rows: rowsOf(store),
          inCommit: () => true,
        });
        // Adapter gathers both the setup and each file's row; decide enforces O1.
        expect(facts.side.setup?.phase).not.toBe("ready");
        expect(decide(facts.side, facts.file(TEST))).toMatchObject({
          state: "result",
          key: KEY_A,
          byTree: true,
        });
        expect(decide(facts.side, facts.file(unkeyed))).toEqual({
          state: "not determined",
          why: { kind: "unkeyed", at: "read" },
        });
        expect(decide(facts.side, facts.file(OTHER))).toEqual(unlistedState);
      }
    });
  });

  it("O2: a daemon refusal precedes a missing row and a key: null row", () => {
    withScratchStore((store) => {
      putRow(store, OTHER, null);
      const ask = queuedAsk({
        refused: [
          { ref: TEST, reason: "needs src/gen-absent.ts" },
          { ref: OTHER, reason: "needs src/gen-unkeyed.ts" },
        ],
      });
      const facts = daemonFacts(store, {
        commit: COMMIT,
        asked: baseAsked({ asks: [ask] }),
        treeId: TREE_ID,
        rows: rowsOf(store),
        inCommit: () => true,
      });

      const missing = facts.file(TEST);
      expect(missing.daemonRefused).toBe("needs src/gen-absent.ts");
      expect(missing.listing).toEqual({ kind: "unlisted" });
      expect(decide(facts.side, missing)).toEqual({
        state: "not comparable",
        why: { kind: "daemon refused", text: "needs src/gen-absent.ts" },
      });

      const unkeyed = facts.file(OTHER);
      expect(unkeyed.daemonRefused).toBe("needs src/gen-unkeyed.ts");
      expect(unkeyed.listing).toEqual({ kind: "unkeyed", at: "read" });
      expect(decide(facts.side, unkeyed)).toEqual({
        state: "not comparable",
        why: { kind: "daemon refused", text: "needs src/gen-unkeyed.ts" },
      });
    });
  });
});
