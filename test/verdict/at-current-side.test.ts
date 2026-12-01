import { describe, expect, it } from "vitest";
import { fileEntry } from "../../src/cli/named-file-lines.js";
import { daemonSide } from "../../src/cli/status-at-now.js";
import { compareSides } from "../../src/cli/status-at-report.js";
import { fileLines } from "../../src/cli/status-at-report-files.js";
import { worktreeLiveness } from "../../src/core/presence/heartbeat.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { A, ADDS, B, C, key, NOW, ref, repoWith } from "../cli/status-wait-fixture.js";
import { check, state } from "../status/helpers.js";
import { result } from "../store/helpers.js";

/*
 * Row 011-475 (folded from the 2026-12-01 recount probe, row 023-104):
 * pins the two cases where `status --at`'s current side and the core's
 * standing word one test file differently on the same store.
 */

const commitFail = () => ({
  state: "fail" as const,
  key: "k" as CheckKey,
  failed: ["adds"],
  origin: { kind: "commit" as const, worktreeId: null, commit: "abc" },
});

describe("status --at's current side beside the core's standing (row 011-475)", () => {
  it("a file queued under its key while results at that key exist: pass there, pending in standing", () => {
    const { repo, store } = repoWith([A], [B]);
    const row = store.testFileKeys.list(repo.mainId, [ref(A)])[0];
    const at = row?.key as CheckKey;
    // Another worktree's run of the same key stored them after this daemon queued the file.
    store.results.putMany([
      result(ADDS, at, { worktreeId: "wt-other" }),
      result(check(A, "holds"), at, { worktreeId: "wt-other" }),
    ]);
    const rows = store.testFileKeys.list(repo.mainId);
    const side = daemonSide({ root: repo.main, worktreeId: repo.mainId, paths: null }, store, rows);
    const daemon = worktreeLiveness(store.worktrees.get(repo.mainId), NOW);
    const [named] = readNamedFiles(store, repo.mainId, repo.main, [ref(A)], daemon, NOW);

    const now = side.state(ref(A));
    const report = compareSides([ref(A)], commitFail, side.state);

    expect(now).toEqual({
      state: "pass",
      key: "key-src/a.test.ts-queued",
      origin: { kind: "worktree", worktreeId: "wt-other", commit: "abc123" },
    });
    expect(named === undefined ? null : fileEntry(named, "squeal")).toEqual({
      project: "",
      path: "src/a.test.ts",
      state: "pending",
      reason: "queued; no run is open and nothing recorded holds it",
      next: "the store records no reason the daemon has not taken it (`squeal status --json` lists each file's state)",
    });
    expect(fileLines(report, "abc1234", true).lines).toEqual([
      "src/a.test.ts: fail -> pass (at abc1234: adds; run in the commit's worktree; now: run in worktree wt-other)",
    ]);
  });

  it("a file with only skipped tests: pass there, skip in standing", () => {
    const { repo, store } = repoWith([], [B]);
    key(store, repo.mainId, C, null);
    const skipped = check(C, "later");
    store.knownStates.upsertMany([state(repo.mainId, skipped, { outcome: "skip", observedAt: 4 })]);
    const row = store.testFileKeys.list(repo.mainId, [ref(C)])[0];
    store.results.putMany([
      result(skipped, row?.key as CheckKey, { outcome: "skip", worktreeId: repo.mainId }),
    ]);
    const rows = store.testFileKeys.list(repo.mainId);
    const side = daemonSide({ root: repo.main, worktreeId: repo.mainId, paths: null }, store, rows);
    const daemon = worktreeLiveness(store.worktrees.get(repo.mainId), NOW);
    const [named] = readNamedFiles(store, repo.mainId, repo.main, [ref(C)], daemon, NOW);

    const now = side.state(ref(C));
    const report = compareSides([ref(C)], commitFail, side.state);

    // 023-107: every test skipped
    expect(now).toEqual({
      state: "pass",
      key: "key-src/c.test.ts-done",
      origin: { kind: "own", worktreeId: repo.mainId, commit: "abc123" },
      everySkipped: true,
    });
    expect(named === undefined ? null : fileEntry(named, "squeal")).toEqual({
      project: "",
      path: "src/c.test.ts",
      state: "current",
      verdict: "skip",
    });
    // 023-107: every test skipped
    expect(fileLines(report, "abc1234", true).lines).toEqual([
      "src/c.test.ts: fail -> pass (every test skipped) (at abc1234: adds; run in the commit's worktree; now: run in this worktree)",
    ]);
  });
});
