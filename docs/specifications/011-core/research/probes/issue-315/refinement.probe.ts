import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it, onTestFinished } from "vitest";
import { createFsHasher } from "../../../../../../src/core/hash/hasher.js";
import { statCandidates } from "../../../../../../src/core/revision/reconcile.js";
import { runnerPartBoundMs } from "../../../../../../src/core/scheduler/runner-work-bound.js";
import { readHeader } from "../../../../../../src/core/state/header.js";
import { DEFAULT_POLICY } from "../../../../../../src/core/types/policy.js";
import { git } from "../../../../../../test/hash/git-repo.js";
import { RUN_MISSING } from "../../../../../../test/helpers/baseline.js";
import { catchUpRepo, catchUpSide } from "../../../../../../test/scheduler/catch-up-fixture.js";

for (const stalled of [false, true]) {
  it(stalled ? "a deliberately stalled refinement outlasts four minutes but is bounded" : "a normal refinement catches up after fast-forward during a tier", async () => {
    const files = [{ path: "test/old.test.ts", ms: 1, imports: [] as string[] }];
    const repo = catchUpRepo(files);
    const side = catchUpSide(repo, repo.main, {
      files, hostSlots: 1, policy: RUN_MISSING, clock: "virtual", cancels: false,
    });
    side.runner.hold();
    await side.scheduler.start();
    await expect.poll(() => side.runner.active).toBe(1);

    let release = () => {};
    const gate = new Promise<void>((resolve) => { release = resolve; });
    onTestFinished(release);
    const invalidate = side.runner.invalidate;
    side.runner.invalidate = async () => { await gate; return invalidate(); };
    const added = ["test/new1.test.ts", "test/new2.test.ts", "test/new3.test.ts"];
    for (const path of added) writeFileSync(join(repo.other, path), `// ${path}\n`);
    git(repo.other, ["add", "test"]);
    git(repo.other, ["commit", "-qm", "add three files"]);
    git(repo.main, ["merge", "--ff-only", "other0"]);
    files.push(...added.map((path) => ({ path, ms: 1, imports: [] as string[] })));
    const hasher = createFsHasher(repo.main, "sha1");
    await side.scheduler.handleBatch({ trigger: "watch", paths: await statCandidates(added, hasher) });
    await side.rest();
    side.runner.release();
    await expect.poll(() => side.runner.active).toBe(0);
    await side.rest();

    const snapshot = (label: string) => {
      const h = readHeader(side.store, side.worktreeId);
      const result = {
        label, revision: h.revision, refinedRevision: h.refinedRevision,
        runnerPartPending: h.runnerPartPending, counts: h.counts,
        testFilesByPhase: h.testFilesByPhase,
        activeRuns: side.runner.active, progress: side.scheduler.refinementProgress?.(),
      };
      writeFileSync(`docs/specifications/011-core/research/probes/issue-315/${stalled ? "stalled" : "normal"}-${label}.json`, `${JSON.stringify(result, null, 2)}\n`);
      return h;
    };
    const before = snapshot("tier-ended");
    expect(before).toMatchObject({ revision: 1, refinedRevision: 0, runnerPartPending: true });
    expect(before.counts.pending).toBe(0);
    expect(before.testFilesByPhase).toMatchObject({ running: 0, queued: 0 });
    expect(side.runner.active).toBe(0);
    if (stalled) {
      side.advance(240_001);
      await side.rest();
      expect(snapshot("after-four-virtual-minutes")).toMatchObject({ runnerPartPending: true });
      const bound = runnerPartBoundMs(DEFAULT_POLICY.runner.timeoutMs);
      expect(bound).toBe(666_000);
      side.advance(bound - 240_001);
      await side.rest();
      await expect.poll(() => readHeader(side.store, side.worktreeId).runnerPartPending).toBe(false);
      snapshot("at-default-bound");
      release();
    } else {
      release();
      await side.quiet();
      expect(snapshot("normal-completion")).toMatchObject({ revision: 1, refinedRevision: 1, runnerPartPending: false });
      for (const path of added) expect(side.current(path)).toBe(true);
    }
  });
}
