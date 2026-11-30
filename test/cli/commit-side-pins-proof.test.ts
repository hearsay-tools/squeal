import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { withGreenDaemon } from "../../src/cli/proof-green.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { linkInstall, write } from "../commit/at-keys-fixture.js";
import {
  KEY_A,
  KEY_B,
  mockDaemons,
  OTHER,
  proofRepo,
  putClosure,
  putKeyRow,
  putOutage,
  putResult,
  REFUSED_LISTING,
  REFUSED_LISTING_NOT_RUN,
  REFUSED_SUMMARY,
  seedRedFailure,
  TEST,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of `squeal proof`'s
 * green-daemon setup and listing words (`proof-green.ts`,
 * `proof-green-rows.ts`), pairs W1 (listing), W2 (daemon), W3-W7, W11
 * (greenNeeds), W16, W17 (daemon), W19 (daemon), and W20 (`withGreenDaemon`).
 */

const optsOf = (
  repo: ReturnType<typeof proofRepo>,
  daemons: ReturnType<typeof mockDaemons>["ports"],
) => ({
  cacheRoot: repo.f.cacheRoot,
  install: linkInstall().install,
  daemons,
});

describe("proof green-daemon setup and listing wording pins (row 023-95)", () => {
  it("W1 proof (listing): commit daemon could not key it keeps runner-call suffix", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, null);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon could not key it (a runner call failed there)",
    });
  });

  it("W2 proof (daemon): no runner lists it when listing completed", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, OTHER, KEY_B);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: `no runner lists it at ${repo.head.slice(0, 9)}`,
    });
  });

  it("W3 proof: listing never completed (dormant remote and openFailed with PROOF_RETRY)", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putOutage(repo.f, tree, `agent37 ${DORMANT_TEXT}`);
    const dormant = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      optsOf(repo, ports),
    );
    expect(dormant.files[0]?.red, dormant.why).toMatchObject({
      end: "unknown",
      reason:
        `its commit daemon at ${repo.head.slice(0, 9)}: tests not listed: remote dormant; ` +
        "run the same squeal proof again to wake it",
    });

    const repo2 = proofRepo();
    withStore(repo2.f, () => {});
    const { ports: ports2 } = mockDaemons(repo2.f, { openFailed: "vitest crashed" });
    const failed = await prove(
      repo2.f,
      { files: [TEST.path], base: repo2.base },
      optsOf(repo2, ports2),
    );
    expect(failed.files[0]?.red, failed.why).toMatchObject({
      end: "unknown",
      reason:
        `its commit daemon at ${repo2.head.slice(0, 9)}: could not open its runners: vitest crashed; ` +
        "run the same squeal proof again to wake it",
    });
  });

  it("W4 proof: commit daemon setup failed", async () => {
    const repo = proofRepo();
    const { ports } = mockDaemons(repo.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: `the commit daemon's setup at ${repo.head.slice(0, 9)} failed: install: exit 1`,
    });
  });

  it("W5 proof: commit daemon tree changed (install and git)", async () => {
    const repo = proofRepo();
    const { ports: byInstall } = mockDaemons(repo.f, {
      setup: { phase: "changed", path: "src/a.ts", by: "install" },
    });
    const r1 = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      optsOf(repo, byInstall),
    );
    expect(r1.files[0]?.red, r1.why).toMatchObject({
      end: "unknown",
      reason: "install changed the checkout: src/a.ts",
    });

    const { ports: byGit } = mockDaemons(repo.f, {
      setup: { phase: "changed", path: "src/a.ts", by: "git" },
    });
    const r2 = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, byGit));
    expect(r2.files[0]?.red, r2.why).toMatchObject({
      end: "unknown",
      reason: "git's checkout rules changed src/a.ts",
    });
  });

  it("W6 proof: still setting up past budget reads not run (budget)", async () => {
    const repo = proofRepo();
    const { ports } = mockDaemons(repo.f, { setup: { phase: "install" } });
    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, timeoutSeconds: 0.2 },
      optsOf(repo, ports),
    );
    expect(res.files[0], res.why).toMatchObject({
      verdict: "not comparable",
      reason: "budget",
      red: { end: "unknown", reason: "not run (budget)" },
    });
  });

  it("W7 proof: unreached problem, late budget, and commitRead failure", async () => {
    const repo = proofRepo();
    const { ports: unreached } = mockDaemons(repo.f, {
      commit: async () => ({ problem: "daemon could not start" }),
    });
    const r1 = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      optsOf(repo, unreached),
    );
    expect(r1.files[0]?.red, r1.why).toMatchObject({
      end: "unknown",
      reason: "daemon could not start",
    });

    const { ports: late } = mockDaemons(repo.f, {
      commit: async () => {
        await sleep(120);
        return { problem: "daemon could not start" };
      },
    });
    const r2 = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, timeoutSeconds: 0.05 },
      optsOf(repo, late),
    );
    expect(r2.files[0]?.red, r2.why).toMatchObject({
      end: "unknown",
      reason: "not run (budget)",
    });

    const { ports: readFail } = mockDaemons(repo.f, {
      commitRead: async () => "socket closed",
    });
    const r3 = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, readFail));
    expect(r3.files[0]?.red, r3.why).toMatchObject({
      end: "unknown",
      reason: `its commit daemon at ${repo.head.slice(0, 9)}: socket closed`,
    });
  });

  it("W11 proof (greenNeeds): file whose closure needs an untracked path", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f);
    write(tree, { "src/gen.ts": "export const value = 1;\n" });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", "src/gen.ts", TEST.path]);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "needs src/gen.ts",
    });
  });

  it("W16 proof: closure not stored for its key", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, KEY_A);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: "its closure at the commit is not stored for its key",
    });
  });

  it("W17 proof (daemon): stored failure with no stage is read as stored", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree), outcome: "fail", withStage: false });

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "fail",
      from: "store",
      stored: true,
      runs: 0,
    });
  });

  it("W19 proof (daemon): remote outage through blockedTexts with PROOF_RETRY", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putOutage(repo.f, tree, REFUSED_SUMMARY, [
      ["daemon", REFUSED_LISTING, REFUSED_LISTING_NOT_RUN],
    ]);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason:
        `its commit daemon at ${repo.head.slice(0, 9)}: tests not listed: ` +
        'remote cmd:lan-1 refused (degraded disk: 12 MB/s); nothing runs here in its place (whenLost "not-run"); ' +
        "run the same squeal proof again to wake it",
    });
  });

  it("W20 proof (daemon): file left undecided by body reads not run (not needed)", async () => {
    // Lowest exported function (`withGreenDaemon`): `proof-files.ts:84` hides `green` when `!decides && from === null`.
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const answer = await withGreenDaemon(
      {
        root: repo.f.root,
        head: repo.head,
        files: [TEST],
        named: new Set([TEST.path]),
        daemons: ports,
        commit: { root: repo.f.root, commit: repo.head, environment: {}, note: () => {} },
        deadline: performance.now() + 60_000,
      },
      async () => undefined,
    );
    expect(answer.files.get(testFileId(TEST))).toEqual({
      end: { end: "unknown", reason: "not run (not needed)" },
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });
});
