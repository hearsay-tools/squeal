import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { recordUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type { CommitSha, EpochMs, RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { linkInstall } from "../commit/at-keys-fixture.js";
import {
  KEY_A,
  KEY_B,
  mockDaemons,
  proofRepo,
  putClosure,
  putKeyRow,
  putOutage,
  putResult,
  REFUSED_SUMMARY,
  seedRedFailure,
  TEST,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { withStore } from "./status-at-kit.js";

const REFUSED_RUN =
  'remote cmd:lan-1 refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")';

/*
 * Row 023-100 (spec 023, card 3): command-level pins of the read moments
 * in proof's green-daemon reader (`proof-green.ts`, `proof-green-rows.ts`,
 * `proof-green-run.ts`) not covered by the earlier pin files:
 * - Moment 2 (`daemonKeyed`): a row with `pending: "running"` at open is
 *   asked and waited on, never short-circuited to budget.
 * - Moment 2 -> Moment 3: stored records captured at open stay fixed even
 *   if the row moves to another key before the body ends.
 * - Moment 2 -> Moment 5: a row that re-keys during the wait reads results
 *   at the post-wait live key (and keeps no result if only the old key has
 *   records).
 * - Moment 5 (`readGreen`): a non-queued ask phase with no records reads
 *   budget even when `row.pending` is null; with records it reads the store;
 *   a failed project setup in `knownStates` does not override `kept no
 *   result`; a removed row reads `no longer listed` even beside a dormant
 *   remote summary; an ask that queued `files: []` still reads `kept no
 *   result`.
 * - Moment 2 -> Moment 6: an open-time `key: null` row keeps its open
 *   listing and gets its per-file `storeOutage` suffix even if keyed later.
 */

const optsOf = (
  repo: ReturnType<typeof proofRepo>,
  daemons: ReturnType<typeof mockDaemons>["ports"],
) => ({
  cacheRoot: repo.f.cacheRoot,
  install: linkInstall().install,
  daemons,
});

describe("proof green-daemon read-moment pins (row 023-100)", () => {
  it("Moment 2: row pending at open is asked and waited on, not budget", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      onWait: () => {
        putKeyRow(repo.f, tree, TEST, KEY_A, null);
        putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree), outcome: "pass" });
      },
    });
    putKeyRow(repo.f, tree, TEST, KEY_A, "running");
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "pass",
      from: "run",
      stored: true,
      runs: 1,
    });
  });

  it("Moment 2 -> Moment 5: re-keying during wait reads the post-wait live key", async () => {
    // Pass lands at the new key B: read from run.
    const repoPass = proofRepo();
    await seedRedFailure(repoPass.f, repoPass.base, repoPass.head, TEST, true);
    const passMock = mockDaemons(repoPass.f, {
      onWait: () => {
        putKeyRow(repoPass.f, passMock.tree, TEST, KEY_B);
        putResult(repoPass.f, TEST, KEY_B, { worktreeId: idOf(passMock.tree), outcome: "pass" });
      },
    });
    putKeyRow(repoPass.f, passMock.tree, TEST, KEY_A);
    putClosure(repoPass.f, passMock.tree, TEST, ["src/a.ts", TEST.path]);

    const rPass = await prove(
      repoPass.f,
      { files: [TEST.path], base: repoPass.base },
      optsOf(repoPass, passMock.ports),
    );
    expect(rPass.files[0]?.green, rPass.why).toMatchObject({
      end: "pass",
      from: "run",
      stored: true,
      runs: 1,
    });

    // Row moves A -> B with no result at B while A gets a pass: reads kept no result.
    const repoMiss = proofRepo();
    await seedRedFailure(repoMiss.f, repoMiss.base, repoMiss.head, TEST, true);
    const missMock = mockDaemons(repoMiss.f, {
      onWait: () => {
        putResult(repoMiss.f, TEST, KEY_A, { worktreeId: idOf(missMock.tree), outcome: "pass" });
        putKeyRow(repoMiss.f, missMock.tree, TEST, KEY_B);
      },
    });
    putKeyRow(repoMiss.f, missMock.tree, TEST, KEY_A);
    putClosure(repoMiss.f, missMock.tree, TEST, ["src/a.ts", TEST.path]);

    const rMiss = await prove(
      repoMiss.f,
      { files: [TEST.path], base: repoMiss.base },
      optsOf(repoMiss, missMock.ports),
    );
    expect(rMiss.files[0]?.green, rMiss.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon kept no result for it",
    });
  });

  it("Moment 5: waiting ask phase reads budget with no result, or store when a result arrived", async () => {
    const repoBudget = proofRepo();
    await seedRedFailure(repoBudget.f, repoBudget.base, repoBudget.head, TEST, true);
    const budgetMock = mockDaemons(repoBudget.f, { askPhase: "waiting" });
    putKeyRow(repoBudget.f, budgetMock.tree, TEST, KEY_A);
    putClosure(repoBudget.f, budgetMock.tree, TEST, ["src/a.ts", TEST.path]);

    const rBudget = await prove(
      repoBudget.f,
      { files: [TEST.path], base: repoBudget.base, timeoutSeconds: 0.25 },
      optsOf(repoBudget, budgetMock.ports),
    );
    expect(rBudget.files[0]?.green, rBudget.why).toMatchObject({
      end: "unknown",
      reason: "not run (budget)",
    });

    const repoStored = proofRepo();
    await seedRedFailure(repoStored.f, repoStored.base, repoStored.head, TEST, true);
    const storedMock = mockDaemons(repoStored.f, {
      askPhase: "waiting",
      select: () => [],
      onAsk: (t) => putResult(repoStored.f, TEST, KEY_A, { worktreeId: idOf(t), outcome: "pass" }),
    });
    putKeyRow(repoStored.f, storedMock.tree, TEST, KEY_A);
    putClosure(repoStored.f, storedMock.tree, TEST, ["src/a.ts", TEST.path]);

    const rStored = await prove(
      repoStored.f,
      { files: [TEST.path], base: repoStored.base, timeoutSeconds: 0.25 },
      optsOf(repoStored, storedMock.ports),
    );
    expect(rStored.files[0]?.green, rStored.why).toMatchObject({
      end: "pass",
      from: "store",
      stored: true,
      runs: 0,
    });
  });

  it("Moment 5: failed project setup in knownStates and empty ask files still read kept no result", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, { select: () => [] });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    withStore(repo.f, (store) => {
      store.knownStates.upsertMany([
        {
          worktreeId: idOf(tree),
          check: { kind: "setup", project: "", testPath: "" },
          outcome: "fail",
          validity: "current",
          pendingPhase: null,
          observedAt: 1 as RevisionNumber,
          commit: repo.head as CommitSha,
          origin: null,
          durationMs: 10 as EpochMs,
          location: null,
          summary: "db down",
          fingerprint: null,
        },
      ]);
    });

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon kept no result for it",
    });
  });

  it("Moment 5: row removed after ask reads no longer listed even beside a dormant summary", async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, true);
    const { tree, ports } = mockDaemons(repo.f, {
      onWait: () => withStore(repo.f, (s) => s.testFileKeys.remove(idOf(tree), [TEST])),
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putOutage(repo.f, tree, `agent37 ${DORMANT_TEXT}`);

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.green, res.why).toMatchObject({
      end: "unknown",
      reason: "its commit daemon no longer lists it",
    });
  });

  it("Moment 2 -> Moment 6: open-time key: null gets per-file storeOutage suffix", async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, null);
    putOutage(repo.f, tree, REFUSED_SUMMARY);
    withStore(repo.f, (store) => {
      store.transaction(() =>
        recordUnknownFiles(
          store,
          idOf(tree),
          [
            {
              testFile: TEST,
              key: KEY_A as CheckKey,
              reason: REFUSED_RUN,
              ran: false,
              samples: [],
              revision: 1 as RevisionNumber,
              at: 100 as EpochMs,
            },
          ],
          () => true,
        ),
      );
    });

    const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, optsOf(repo, ports));
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason:
        "its commit daemon could not key it (a runner call failed there): " +
        'remote cmd:lan-1 refused (degraded disk: 12 MB/s); nothing runs here in its place (whenLost "not-run"); ' +
        "the side stays unknown; run the proof again once the remote is ready",
    });
  });
});
