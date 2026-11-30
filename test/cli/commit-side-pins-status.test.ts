import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { storedReason } from "../../src/core/daemon/at-asks.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { ref } from "../commit/at-keys-fixture.js";
import {
  atOf,
  CALLER_WT,
  KEY_A,
  KEY_B,
  mockDaemons,
  OTHER,
  putKeyRow,
  putOutage,
  putResult,
  runDaemon,
  TEST,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { NO_DAEMONS, run, testOf, withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of `status --at`'s
 * commit-daemon words (`status-at-commit-rows.ts`), pairs W1-W13.
 */

describe("status --at commit-daemon wording pins W1-W13 (row 023-95)", () => {
  it("W1 status: commit daemon could not key it", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, null),
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: "its commit daemon could not key it",
    });
  });

  it("W2 status (daemon): lists no such test file when listing completed", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, OTHER, KEY_B),
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: `its commit daemon lists no such test file at ${repo.base.slice(0, 9)}`,
    });
  });

  it("W3 status: listing never completed (dormant remote and openFailed with RUN_RETRY)", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putOutage(repo.f, tree, `agent37 ${DORMANT_TEXT}`);
    const dormant = await runDaemon(repo, ports);
    expect(atOf(dormant.out, TEST.path), dormant.err).toEqual({
      state: "not determined",
      reason:
        `its commit daemon at ${repo.base.slice(0, 9)}: tests not listed: remote dormant; ` +
        "run the same squeal status --at --run again to wake it",
    });

    const repo2 = twoCommitRepo();
    const { ports: ports2 } = mockDaemons(repo2.f, { openFailed: "vitest crashed" });
    const failed = await runDaemon(repo2, ports2);
    expect(atOf(failed.out, TEST.path), failed.err).toEqual({
      state: "not determined",
      reason:
        `its commit daemon at ${repo2.base.slice(0, 9)}: could not open its runners: vitest crashed; ` +
        "run the same squeal status --at --run again to wake it",
    });
  });

  it("W4 status: commit daemon setup failed", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not run",
      reason: "setup",
      setup: "install: exit 1",
    });
  });

  it("W5 status: commit daemon tree changed (install and git)", async () => {
    const repo = twoCommitRepo();
    const { ports: byInstall } = mockDaemons(repo.f, {
      setup: { phase: "changed", path: "src/a.ts", by: "install" },
    });
    const r1 = await runDaemon(repo, byInstall);
    expect(atOf(r1.out, TEST.path), r1.err).toEqual({
      state: "not comparable",
      reason: "install changed the checkout: src/a.ts",
    });

    const { ports: byGit } = mockDaemons(repo.f, {
      setup: { phase: "changed", path: "src/a.ts", by: "git" },
    });
    const r2 = await runDaemon(repo, byGit);
    expect(atOf(r2.out, TEST.path), r2.err).toEqual({
      state: "not comparable",
      reason: "git's checkout rules changed src/a.ts",
    });
  });

  it("W6 status: commit daemon still setting up", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      setup: { phase: "install" },
      askPhase: "waiting",
    });
    const res = await runDaemon(repo, ports, { waitMs: 0 });
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "no result",
      key: "",
      pending: "setting up",
    });
  });

  it("W7 status: no daemon reached (problem) and no commit daemon serves (join)", async () => {
    const repo = twoCommitRepo();
    const unreached = await run(
      repo.f,
      { commit: repo.base, paths: [TEST.path], json: true, run: { allMissing: false } },
      { cacheRoot: repo.f.cacheRoot, daemons: NO_DAEMONS },
    );
    expect(atOf(unreached.out, TEST.path), unreached.err).toEqual({
      state: "not determined",
      reason: "no daemon in this test",
    });

    const joined = await run(
      repo.f,
      { commit: repo.base, paths: [TEST.path], json: true, waitMs: 0 },
      { cacheRoot: repo.f.cacheRoot, daemons: NO_DAEMONS },
    );
    expect(atOf(joined.out, TEST.path), joined.err).toEqual({
      state: "not determined",
      reason: `no commit daemon serves ${repo.base.slice(0, 9)}`,
    });
  });

  it("W9 status (daemon): commit lacks the file", async () => {
    const NEW = ref("test/new.test.ts");
    const repo = twoCommitRepo({}, { [NEW.path]: testOf("a", 2) });
    const { ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A),
    });
    const res = await runDaemon(repo, ports, { paths: [NEW.path] });
    expect(atOf(res.out, NEW.path), res.err).toEqual({ state: "absent" });
  });

  it("W11 status: daemon refused file needing untracked path", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      refused: [{ ref: TEST, reason: "needs src/gen.ts" }],
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not comparable",
      reason: "needs src/gen.ts",
    });
  });

  it("W12 status: folder reader with only another tree's result", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      ownOnly: [{ ref: TEST, reason: storedReason("test/fixtures/") }],
      onAsk: (t) => {
        putKeyRow(repo.f, t, TEST, KEY_A);
        putResult(repo.f, TEST, KEY_A, { worktreeId: CALLER_WT });
      },
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not comparable",
      reason:
        "needs test/fixtures/: its stored result ran in another worktree, whose listing of it is not recorded",
    });
  });

  it("W13 status: row gone after the ask reads as unlisted (W2)", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A),
      onWait: () => {
        withStore(repo.f, (s) => s.testFileKeys.remove(idOf(tree), [TEST]));
      },
    });
    const res = await runDaemon(repo, ports);
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: `its commit daemon lists no such test file at ${repo.base.slice(0, 9)}`,
    });
  });
});
