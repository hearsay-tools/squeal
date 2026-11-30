import { describe, expect, it, vi } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { statusAtCommand } from "../../src/cli/status-at.js";
import type { CommitSha, EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import { keying } from "../commit/at-keys-fixture.js";
import {
  atOf,
  KEY_A,
  KEY_B,
  mockDaemons,
  putKeyRow,
  putKnownState,
  putResult,
  TEST,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { RELAUNCH, withStore } from "./status-at-kit.js";

/*
 * Row 023-98 (review 0.1.685 B1): command-level pins of `rowsSide`'s two
 * row-snapshot moments around `await committedBlobs`:
 * (1) early snapshot supplies each file's row, key and own pending mark;
 * (2) later snapshot supplies queued-file reasons (queue pending, later-row
 *     pending, stored at another key, project setup failure, kept summary).
 */

const hook = vi.hoisted(() => ({
  duringTreeRead: null as null | (() => void),
  hits: 0,
}));

vi.mock("../../src/core/commit/tree.js", async (original) => {
  const actual = await original<typeof import("../../src/core/commit/tree.js")>();
  return {
    ...actual,
    committedBlobs: async (...args: Parameters<typeof actual.committedBlobs>) => {
      const fromRows = new Error().stack?.includes("status-at-commit-rows") === true;
      const answer = await actual.committedBlobs(...args);
      if (fromRows && hook.duringTreeRead !== null) {
        hook.hits += 1;
        hook.duringTreeRead();
      }
      return answer;
    },
  };
});

async function runStatus(
  repo: ReturnType<typeof twoCommitRepo>,
  ports: ReturnType<typeof mockDaemons>["ports"],
  duringTreeRead?: () => void,
) {
  hook.hits = 0;
  hook.duringTreeRead = duringTreeRead ?? null;
  const out: string[] = [];
  const err: string[] = [];
  try {
    const code = await statusAtCommand(
      {
        commit: repo.base,
        paths: [TEST.path],
        json: true,
        run: { allMissing: false },
        waitMs: 0,
      },
      {
        cwd: repo.f.root,
        relaunch: RELAUNCH,
        now: () => 1_900_000_000_000,
        stdout: (s) => out.push(s),
        stderr: (s) => err.push(s),
      },
      { ...keying(repo.f), daemons: ports },
    );
    const raw = out.join("");
    const json = JSON.parse(raw) as {
      readonly run: { readonly commit: { readonly known: number } };
    };
    return { code, raw, json, err: err.join("") };
  } finally {
    hook.duringTreeRead = null;
  }
}

describe("status --at row-snapshot pins around committedBlobs (023-98 B1)", () => {
  it("(a) key A has pass, row moves A -> B (fail) during read: keeps pass at key A, known 1", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree), outcome: "pass" });
    putResult(repo.f, TEST, KEY_B, { worktreeId: idOf(tree), outcome: "fail" });

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_B));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "pass",
      key: KEY_A,
      origin: { kind: "commit", worktreeId: idOf(tree), commit: "abc123" },
    });
    expect(res.json.run.commit.known, res.err).toBe(1);
  });

  it("(b) key A has no result, row moves A -> B (fail) during read for queued file: stored at another key, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_B, { worktreeId: idOf(tree), outcome: "fail" });

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_B));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: "the daemon stored it at key pin-key-b, not at this call's pin-key-a",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });

  it("(c) key A has pass, row removed during read: keeps pass at key A, known 1", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree), outcome: "pass" });

    const res = await runStatus(repo, ports, () =>
      withStore(repo.f, (s) => s.testFileKeys.remove(idOf(tree), [TEST])),
    );
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "pass",
      key: KEY_A,
      origin: { kind: "commit", worktreeId: idOf(tree), commit: "abc123" },
    });
    expect(res.json.run.commit.known, res.err).toBe(1);
  });

  it("(d) captured key A with no result, queued file listed pending in queue: pending queued, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      select: () => [TEST],
      askPhase: "selecting",
    });
    putKeyRow(repo.f, tree, TEST, KEY_A, "running");

    const res = await runStatus(repo, ports);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "no result",
      key: KEY_A,
      pending: "queued",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });

  it("(e) captured key A with no result, later row pending while early row was not: pending running, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A, null);

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_A, "running"));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "no result",
      key: KEY_A,
      pending: "running",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });

  it("(f) early row pending, later row not pending, failed project setup recorded: setup wins, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A, "running");
    putKnownState(repo.f, tree, {
      check: { kind: "setup", project: "", testPath: "" },
      outcome: "fail",
      validity: "current",
      pendingPhase: null,
      observedAt: 1 as RevisionNumber,
      commit: repo.base as CommitSha,
      origin: null,
      durationMs: 10 as EpochMs,
      location: null,
      summary: "db down",
      fingerprint: null,
    });

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_A, null));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "not run",
      reason: "setup",
      setup: "tests: db down",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });

  it("(g) early row pending, later row not pending, kept unknown summary recorded: summary wins, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [TEST] });
    putKeyRow(repo.f, tree, TEST, KEY_A, "running");
    putKnownState(repo.f, tree, {
      check: { kind: "file", project: "", testPath: TEST.path },
      outcome: "unknown",
      validity: "unknown",
      pendingPhase: null,
      observedAt: 1 as RevisionNumber,
      commit: repo.base as CommitSha,
      origin: null,
      durationMs: null,
      location: null,
      summary: "worker exited 1",
      fingerprint: null,
    });

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_A, null));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: "its run kept no result: worker exited 1",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });

  it("(h) unqueued file whose early row is pending (later row cleared): keeps early row pending, known 0", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, { select: () => [] });
    putKeyRow(repo.f, tree, TEST, KEY_A, "running");

    const res = await runStatus(repo, ports, () => putKeyRow(repo.f, tree, TEST, KEY_A, null));
    expect(hook.hits).toBe(1);
    expect(atOf(res.raw, TEST.path), res.err).toEqual({
      state: "no result",
      key: KEY_A,
      pending: "running",
    });
    expect(res.json.run.commit.known, res.err).toBe(0);
  });
});
