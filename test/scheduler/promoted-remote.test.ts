import { expect, it, onTestFinished } from "vitest";
import { createPermitPool } from "../../src/core/capacity/pool.js";
import cases from "../contracts/promoted-tier/cases.json" with { type: "json" };
import { RUN_MISSING } from "../helpers/baseline.js";
import { batchesOf, Gate, X } from "./batch-fixture.js";
import { catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { ref, settle } from "./tier-yields-fixture.js";

// 011-499: all files in one named batch, one runner worker per granted slot.
it.each(cases)("promoted tier: $name", async (c) => {
  const paths = Array.from({ length: c.files }, (_, i) => `test/p${i}.test.ts`);
  const files = [
    { path: X, ms: 10, imports: ["src/x.ts"] },
    ...paths.map((path) => ({ path, ms: c.durationMs, imports: ["src/p.ts"] })),
  ];
  const repo = catchUpRepo(files);
  const side = catchUpSide(repo, repo.main, {
    files,
    hostSlots: c.localSlots,
    timeoutMs: c.timeoutMs,
    clock: "virtual",
    policy: RUN_MISSING,
    wrapRunner(runner) {
      Object.assign(runner.traits, {
        promotedRunsRemotely: () => true,
        remoteGrant: () => c.remoteGrant,
      });
      return runner;
    },
  });
  await side.scheduler.start();
  await settle(side);
  const gate = new Gate();
  onTestFinished(() => gate.stop());
  side.runner.holdOf = () => gate.wait();
  await side.edit("watch", "src/x.ts", "config.json");
  await settle(side);
  await side.scheduler.promote(
    paths.map((path) => ref(path)),
    600_000,
  );
  const pool = createPermitPool({
    dir: repo.poolDir,
    owner: { pid: process.pid, worktreeId: "other" },
    hostSlots: c.localSlots,
    cores: null,
  });
  onTestFinished(() => pool.close());
  const occupy = () => {
    const lease = pool.acquire(c.localSlots, "fast", 1, "checkpoint");
    expect(lease?.grant).toBe(c.localSlots);
    return lease;
  };
  if (c.localBusy) occupy();
  const base = side.runner.runs.length;
  let done = 0;
  for (const [i, count] of c.chunks.entries()) {
    gate.release();
    await settle(side);
    const run = side.runner.runs[base + i];
    expect(run?.files).toHaveLength(count);
    expect(run?.background).toBe(false);
    expect(run?.workers).toBeUndefined();
    if (!c.localBusy) occupy()?.release();
    expect(paths.filter((path) => side.current(path))).toHaveLength(done);
    expect([...batchesOf(side).values()][0]?.estimatedEnd).toBe(
      side.now() + (c.estimatesMs[i] ?? 0),
    );
    done += count;
  }
  gate.stop();
  await settle(side);
  expect(paths.every((path) => side.current(path))).toBe(true);
  expect(batchesOf(side).size).toBe(0);
});
