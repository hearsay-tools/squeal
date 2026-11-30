import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { CommitSha, EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import { ref } from "../commit/at-keys-fixture.js";
import {
  atOf,
  CALLER_WT,
  KEY_A,
  KEY_B,
  mockDaemons,
  OTHER,
  putKeyRow,
  putKnownState,
  putOutage,
  putResult,
  REFUSED_LISTING,
  REFUSED_LISTING_NOT_RUN,
  REFUSED_SUMMARY,
  runDaemon,
  TEST,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { testOf } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of `status --at`'s
 * post-wait and daemon-reason words (`status-at-commit-rows.ts`,
 * `status-at-after.ts`, `status-at-commit-ask.ts`), pairs W14-W24.
 */

describe("status --at commit-daemon wording pins W14-W24 (row 023-95)", () => {
  it("W14 status: no result after wait (unknown summary vs bare no result)", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A),
    });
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
    const withSummary = await runDaemon(repo, ports);
    expect(atOf(withSummary.out, TEST.path), withSummary.err).toEqual({
      state: "not determined",
      reason: "its run kept no result: worker exited 1",
    });

    const repo2 = twoCommitRepo();
    const { ports: ports2 } = mockDaemons(repo2.f, {
      onAsk: (t) => putKeyRow(repo2.f, t, TEST, KEY_A),
    });
    const bare = await runDaemon(repo2, ports2);
    expect(atOf(bare.out, TEST.path), bare.err).toEqual({ state: "no result", key: KEY_A });
  });

  it("W15 status: still queued or running at the end", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A, "running"),
    });
    const running = await runDaemon(repo, ports);
    expect(atOf(running.out, TEST.path), running.err).toEqual({
      state: "no result",
      key: KEY_A,
      pending: "running",
    });

    const repo2 = twoCommitRepo();
    const { ports: queuedPorts } = mockDaemons(repo2.f, {
      askPhase: "selecting",
      onAsk: (t) => putKeyRow(repo2.f, t, TEST, KEY_A),
    });
    const queued = await runDaemon(repo2, queuedPorts, { waitMs: 0 });
    expect(atOf(queued.out, TEST.path), queued.err).toEqual({
      state: "no result",
      key: KEY_A,
      pending: "queued",
    });
  });

  it("W17 status (daemon): stored failure with no stage is read as stored", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(t), outcome: "fail", withStage: false });
      },
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "fail",
      key: KEY_A,
      failed: ["value"],
      origin: { kind: "commit" },
    });
  });

  it("W18 status: origin kind distinguishes commit worktree, own and another worktree", async () => {
    const THIRD = ref("test/c.test.ts");
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2), [THIRD.path]: testOf("a", 2) });
    const ownId = worktreeIdFor(repo.f.root);
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putKeyRow(repo.f, t, OTHER, KEY_B);
        putKeyRow(repo.f, t, THIRD, "pin-key-c");
        putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(t) });
        putResult(repo.f, OTHER, KEY_B, { worktreeId: ownId });
        putResult(repo.f, THIRD, "pin-key-c", { worktreeId: CALLER_WT });
      },
    });
    const res = await runDaemon(repo, ports, { paths: [TEST.path, OTHER.path, THIRD.path] });
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "pass",
      origin: { kind: "commit" },
    });
    expect(atOf(res.out, OTHER.path), res.err).toMatchObject({
      state: "pass",
      origin: { kind: "own" },
    });
    expect(atOf(res.out, THIRD.path), res.err).toMatchObject({
      state: "pass",
      origin: { kind: "worktree" },
    });
  });

  it("W19 status: remote outage in reason through unlistedWhy", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putOutage(repo.f, tree, REFUSED_SUMMARY, [
      ["daemon", REFUSED_LISTING, REFUSED_LISTING_NOT_RUN],
    ]);
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason:
        `its commit daemon at ${repo.base.slice(0, 9)}: tests not listed: ` +
        'remote cmd:lan-1 refused (degraded disk: 12 MB/s); nothing runs here in its place (whenLost "not-run"); ' +
        "run the same squeal status --at --run again to wake it",
    });
  });

  it("W22 status: ask refused as problem, and failed ask defaults to 'the ask failed'", async () => {
    const repo = twoCommitRepo();
    const { ports: refusedPorts } = mockDaemons(repo.f, {
      commitAsk: async () => "commit daemon busy",
    });
    const refused = await runDaemon(repo, refusedPorts);
    expect(atOf(refused.out, TEST.path), refused.err).toEqual({
      state: "not determined",
      reason: "commit daemon busy",
    });

    const repo2 = twoCommitRepo();
    const { ports: failedPorts } = mockDaemons(repo2.f, { askPhase: "failed" });
    const failed = await runDaemon(repo2, failedPorts);
    expect(JSON.parse(failed.out).run.commit.problem, failed.err).toBe("the ask failed");

    const repo3 = twoCommitRepo();
    const { ports: customPorts } = mockDaemons(repo3.f, {
      askPhase: "failed",
      askText: "daemon rejected change",
    });
    const custom = await runDaemon(repo3, customPorts);
    expect(JSON.parse(custom.out).run.commit.problem, custom.err).toBe("daemon rejected change");
  });

  it("W23 status: project setup failed in the daemon", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A),
    });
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
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not run",
      reason: "setup",
      setup: "tests: db down",
    });
  });

  it("W24 status: change did not select it (unchecked, complete, incomplete)", async () => {
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2) });
    const { ports: unchecked } = mockDaemons(repo.f, {
      select: () => [TEST],
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putKeyRow(repo.f, t, OTHER, KEY_B);
      },
    });
    const r1 = await runDaemon(repo, unchecked, { paths: [] });
    expect(atOf(r1.out, OTHER.path), r1.err).toEqual({
      state: "no result",
      key: KEY_B,
      notSelected: true,
      closure: "unchecked",
    });

    const { ports: withIncomplete } = mockDaemons(repo.f, {
      select: () => [TEST],
      incomplete: { "": [OTHER.path] },
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putKeyRow(repo.f, t, OTHER, KEY_B);
      },
    });
    const r2 = await runDaemon(repo, withIncomplete, { paths: [] });
    expect(atOf(r2.out, OTHER.path), r2.err).toEqual({
      state: "no result",
      key: KEY_B,
      notSelected: true,
      closure: "incomplete",
    });

    const { ports: complete } = mockDaemons(repo.f, {
      select: () => [TEST],
      incomplete: { "": [] },
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putKeyRow(repo.f, t, OTHER, KEY_B);
      },
    });
    const r3 = await runDaemon(repo, complete, { paths: [] });
    expect(atOf(r3.out, OTHER.path), r3.err).toEqual({
      state: "no result",
      key: KEY_B,
      notSelected: true,
      closure: "complete",
    });
  });
});
