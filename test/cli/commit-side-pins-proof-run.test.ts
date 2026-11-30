import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { storedReason } from "../../src/core/daemon/at-asks.js";
import { linkInstall } from "../commit/at-keys-fixture.js";
import {
  CALLER_WT,
  type CommitDaemonMock,
  KEY_A,
  mockDaemons,
  proofRepo,
  putClosure,
  putKeyRow,
  putResult,
  seedRedFailure,
  TEST,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of `squeal proof`'s
 * green-daemon post-ask words (`proof-green-run.ts`), pairs W1 (after ask),
 * W11 (daemon refused), W12, W13, W14, W15, W18 and W22. Each test seeds
 * the red side's assertion failure once so green reaches `askGreen` and
 * `readGreen` through `prove()` without running vitest.
 */

async function proveAfterAsk(
  mock: CommitDaemonMock,
  extraArgs: { readonly timeoutSeconds?: number } = {},
) {
  const repo = proofRepo();
  await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
  const { tree, ports } = mockDaemons(repo.f, mock);
  putKeyRow(repo.f, tree, TEST, KEY_A);
  putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
  const res = await prove(
    repo.f,
    { files: [TEST.path], base: repo.base, ...extraArgs },
    { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
  );
  return { repo, tree, res };
}

describe("proof green-daemon post-ask wording pins (row 023-95)", () => {
  it("W1 proof (after ask): commit daemon could not key it without runner-call suffix", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      onWait: () => putKeyRow(repo.f, tree, TEST, null),
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon could not key it",
      from: null,
      stored: false,
      runs: 0,
    });
  });

  it("W11 proof (daemon refused): carries the daemon's refusal text", async () => {
    const { res } = await proveAfterAsk({
      refused: [{ ref: TEST, reason: "needs src/gen.ts (from daemon)" }],
    });
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "needs src/gen.ts (from daemon)",
    });
  });

  it("W12 proof: folder reader with only another tree's result reads unknown with ownOnly reason", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      ownOnly: [{ ref: TEST, reason: storedReason("test/fixtures/") }],
      onWait: () => putResult(repo.f, TEST, KEY_A, { worktreeId: CALLER_WT }),
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason:
        "needs test/fixtures/: its stored result ran in another worktree, whose listing of it is not recorded",
      from: null,
      stored: false,
      runs: 0,
    });
  });

  it("W13 proof: row gone after the ask reads 'its commit daemon no longer lists it'", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      onWait: () => withStore(repo.f, (s) => s.testFileKeys.remove(idOf(tree), [TEST])),
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon no longer lists it",
    });
  });

  it("W14 proof: no result after wait reads 'its commit daemon kept no result for it'", async () => {
    const { res } = await proveAfterAsk({});
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon kept no result for it",
    });
  });

  it("W15 proof: still pending after wait reads not run (budget)", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      onWait: () => putKeyRow(repo.f, tree, TEST, KEY_A, "running"),
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0], res.why).toMatchObject({
      verdict: "not comparable",
      reason: "budget",
      green: { end: "unknown", reason: "not run (budget)" },
    });
  });

  it("W18 proof: commit worktree result reads from 'run' (runs 1); foreign result reads from 'store' (runs 0)", async () => {
    const repoOwn = proofRepo();
    await seedRedFailure(repoOwn.f, repoOwn.base, repoOwn.head, TEST, true);
    const own = mockDaemons(repoOwn.f, {
      onWait: () => putResult(repoOwn.f, TEST, KEY_A, { worktreeId: idOf(own.tree) }),
    });
    putKeyRow(repoOwn.f, own.tree, TEST, KEY_A);
    putClosure(repoOwn.f, own.tree, TEST, ["src/a.ts", TEST.path]);
    const rOwn = await prove(
      repoOwn.f,
      { files: [TEST.path], base: repoOwn.base },
      { cacheRoot: repoOwn.f.cacheRoot, install: linkInstall().install, daemons: own.ports },
    );
    expect(rOwn.files[0]?.green, rOwn.why).toMatchObject({
      end: "pass",
      from: "run",
      stored: true,
      runs: 1,
    });

    const repoForeign = proofRepo();
    await seedRedFailure(repoForeign.f, repoForeign.base, repoForeign.head, TEST, true);
    const foreign = mockDaemons(repoForeign.f, {
      onWait: () => putResult(repoForeign.f, TEST, KEY_A, { worktreeId: CALLER_WT }),
    });
    putKeyRow(repoForeign.f, foreign.tree, TEST, KEY_A);
    putClosure(repoForeign.f, foreign.tree, TEST, ["src/a.ts", TEST.path]);
    const rForeign = await prove(
      repoForeign.f,
      { files: [TEST.path], base: repoForeign.base },
      {
        cacheRoot: repoForeign.f.cacheRoot,
        install: linkInstall().install,
        daemons: foreign.ports,
      },
    );
    expect(rForeign.files[0]?.green, rForeign.why).toMatchObject({
      end: "pass",
      from: "store",
      stored: true,
      runs: 0,
    });
  });

  it("W22 proof: ask refused ('took no run'), not kept ('kept no ask'), and ask failed", {
    timeout: 30_000,
  }, async () => {
    const refused = await proveAfterAsk({ commitAsk: async () => "busy" });
    expect(refused.res.files[0]?.green, refused.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${refused.repo.head.slice(0, 9)} took no run: busy`,
    });

    const notKept = await proveAfterAsk({ asks: () => [] });
    expect(notKept.res.files[0]?.green, notKept.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${notKept.repo.head.slice(0, 9)} kept no ask`,
    });

    const failedDefault = await proveAfterAsk({ askPhase: "failed" });
    expect(failedDefault.res.files[0]?.green, failedDefault.res.why).toMatchObject({
      end: "unknown",
      reason: "the commit daemon's ask failed",
    });

    const failedCustom = await proveAfterAsk({ askPhase: "failed", askText: "ask crashed" });
    expect(failedCustom.res.files[0]?.green, failedCustom.res.why).toMatchObject({
      end: "unknown",
      reason: "ask crashed",
    });
  });
});
