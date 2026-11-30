import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { linkInstall } from "../commit/at-keys-fixture.js";
import {
  atOf,
  type CommitDaemonMock,
  KEY_A,
  mockDaemons,
  proofRepo,
  putClosure,
  putKeyRow,
  putResult,
  runDaemon,
  seedRedFailure,
  TEST,
  type TwoCommitRepo,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3; review 0.1.682 repair): rule-order pins
 * for blockers B1 and B2:
 * - B1 proof: daemon setup failed or still installing past budget overrides
 *   a stored pass or key: null row in the store (`proof-green.ts:124-134`).
 * - B2 proof: ask refused, not kept, or failed overrides a pass arriving
 *   during `commitAsk`, and a refused ask overrides a missing or null-key row
 *   (`proof-green-run.ts:61-69,81-84`).
 * - B2 status: failed ask with a keyed row and no result puts "the ask failed"
 *   in `run.commit.problem` while the file reads `{ state: "no result", key }`.
 */

async function proveAfterGreenKey(
  mockOf: (repo: TwoCommitRepo) => CommitDaemonMock,
  extraArgs: { readonly timeoutSeconds?: number } = {},
) {
  const repo = proofRepo();
  await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
  const { tree, ports } = mockDaemons(repo.f, mockOf(repo));
  putKeyRow(repo.f, tree, TEST, KEY_A);
  putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
  const res = await prove(
    repo.f,
    { files: [TEST.path], base: repo.base, ...extraArgs },
    { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
  );
  return { repo, tree, res };
}

describe("commit-side rule-order pins B1 and B2 (row 023-95, review 0.1.682)", () => {
  it("B1 proof: setup failed overrides stored pass and key: null row", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const withPass = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    const failedReason = `the commit daemon's setup at ${repo.head.slice(0, 9)} failed: install: exit 1`;
    // `proof-files.ts:76,84`: when green fails in `readyTree` before `body`, its unknown side
    // stands for `red` and `green` is omitted (`null`), never returning the stored pass.
    expect(withPass.files[0], withPass.why).toMatchObject({
      verdict: "not comparable",
      reason: failedReason,
      red: {
        end: "unknown",
        reason: failedReason,
        from: null,
        stored: false,
        notStored: null,
        runs: 0,
      },
      green: null,
    });

    const repoNull = proofRepo();
    const { tree: nullTree, ports: nullPorts } = mockDaemons(repoNull.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    putKeyRow(repoNull.f, nullTree, TEST, null);

    const withNull = await prove(
      repoNull.f,
      { files: [TEST.path], base: repoNull.base },
      { cacheRoot: repoNull.f.cacheRoot, install: linkInstall().install, daemons: nullPorts },
    );
    const nullReason = `the commit daemon's setup at ${repoNull.head.slice(0, 9)} failed: install: exit 1`;
    expect(withNull.files[0], withNull.why).toMatchObject({
      verdict: "not comparable",
      reason: nullReason,
      red: {
        end: "unknown",
        reason: nullReason,
        from: null,
        stored: false,
        notStored: null,
        runs: 0,
      },
      green: null,
    });
  });

  it("B1 proof: setup still installing past budget overrides stored pass", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f, { setup: { phase: "install" } });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, timeoutSeconds: 0.2 },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0], res.why).toMatchObject({
      verdict: "not comparable",
      reason: "budget",
      red: {
        end: "unknown",
        reason: "not run (budget)",
        from: null,
        stored: false,
        notStored: null,
        runs: 0,
      },
      green: null,
    });
  });

  it("B2 proof: ask refused, not kept, or failed overrides a pass arriving during commitAsk", {
    timeout: 30_000,
  }, async () => {
    const refused = await proveAfterGreenKey((repo) => ({
      commitAsk: async (t) => {
        putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(t) });
        return "busy";
      },
    }));
    expect(refused.res.files[0]?.green, refused.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${refused.repo.head.slice(0, 9)} took no run: busy`,
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });

    const notKept = await proveAfterGreenKey((repo) => ({
      onAsk: (t) => putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(t) }),
      asks: () => [],
    }));
    expect(notKept.res.files[0]?.green, notKept.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${notKept.repo.head.slice(0, 9)} kept no ask`,
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });

    const failed = await proveAfterGreenKey((repo) => ({
      onAsk: (t) => putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(t) }),
      askPhase: "failed",
    }));
    expect(failed.res.files[0]?.green, failed.res.why).toMatchObject({
      end: "unknown",
      reason: "the commit daemon's ask failed",
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });

  it("B2 proof: refused ask overrides missing row and key: null", { timeout: 30_000 }, async () => {
    const absent = await proveAfterGreenKey((repo) => ({
      commitAsk: async (t) => {
        withStore(repo.f, (s) => s.testFileKeys.remove(idOf(t), [TEST]));
        return "busy";
      },
    }));
    expect(absent.res.files[0]?.green, absent.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${absent.repo.head.slice(0, 9)} took no run: busy`,
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });

    const unkeyed = await proveAfterGreenKey((repo) => ({
      commitAsk: async (t) => {
        putKeyRow(repo.f, t, TEST, null);
        return "busy";
      },
    }));
    expect(unkeyed.res.files[0]?.green, unkeyed.res.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${unkeyed.repo.head.slice(0, 9)} took no run: busy`,
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });

  it("B2 status: failed ask with keyed row and no result sets run.commit.problem and keeps file as no result", async () => {
    const repo = twoCommitRepo();
    const { ports } = mockDaemons(repo.f, {
      askPhase: "failed",
      onAsk: (t) => putKeyRow(repo.f, t, TEST, KEY_A),
    });
    const res = await runDaemon(repo, ports);
    expect(JSON.parse(res.out).run.commit.problem, res.err).toBe("the ask failed");
    expect(atOf(res.out, TEST.path), res.err).toEqual({ state: "no result", key: KEY_A });
  });
});
