import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import type { DaemonLoop } from "../../src/core/daemon-loop/index.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { storePaths } from "../../src/core/store/paths.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { CandidateBatch } from "../../src/core/types/watcher.js";
import { createVitestAdapter } from "../../src/runners/vitest/index.js";
import { SLOW } from "../scheduler/cleanup.js";
import { RecordingSink } from "../scheduler/recording-sink.js";
import { createRepo, openRepoStore } from "../scheduler/repo.js";

/*
 * Row 025-52 (spec 025 D16, `research/start-writes.md` Q3): the loop's
 * `watching` resolves once the feed watches, while its start pass still
 * waits in the scheduler (there, behind the lock a dormant listing's apply
 * turn holds). `start` resolves once that pass went through, and says
 * whether it did. A named wait's pass queues behind it.
 */

/** Each batch the scheduler is handed while `armed`, held until the test lets it go. */
const held = vi.hoisted(() => ({
  armed: false,
  batches: [] as { readonly batch: unknown; go: () => void; fail: (error: Error) => void }[],
}));

vi.mock("../../src/core/scheduler/scheduler.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/scheduler/scheduler.js")>();
  return {
    ...actual,
    createScheduler: (options: Parameters<typeof actual.createScheduler>[0]) => {
      const scheduler = actual.createScheduler(options);
      return new Proxy(scheduler, {
        get(target, prop) {
          const value: unknown = Reflect.get(target, prop, target);
          if (prop !== "handleBatch") {
            return typeof value === "function" ? value.bind(target) : value;
          }
          return async (batch: CandidateBatch) => {
            if (held.armed) {
              await new Promise<void>((go, fail) => held.batches.push({ batch, go, fail }));
            }
            return target.handleBatch(batch);
          };
        },
      });
    },
  };
});

const { createDaemonLoop } = await import("../../src/core/daemon-loop/index.js");

async function loopOn(repo: ReturnType<typeof createRepo>) {
  const store = openRepoStore(repo.commonDir);
  const root = repo.main;
  const worktreeId = worktreeIdFor(root);
  const runner = await createVitestAdapter({ root });
  const errors: Error[] = [];
  const loop: DaemonLoop = createDaemonLoop({
    root,
    worktreeId,
    store,
    runner,
    sink: new RecordingSink(store, worktreeId),
    policy: DEFAULT_POLICY,
    squealVersion: "0.0.0-test",
    runsDir: storePaths(repo.commonDir).runsDir,
    onError: (error) => errors.push(error),
    timings: { reconcileIntervalMs: 60_000 },
  });
  const close = async () => {
    held.armed = false;
    for (const b of held.batches.splice(0)) b.go();
    await loop.close();
    await runner.close();
  };
  const revision = () => store.revisions.latest(worktreeId)?.number ?? 0;
  return { root, loop, errors, close, revision };
}

/** Whether `promise` settled by the next macrotask. */
async function settled(promise: Promise<unknown>): Promise<boolean> {
  let done = false;
  void promise.then(
    () => (done = true),
    () => (done = true),
  );
  await new Promise((resolve) => setTimeout(resolve, 50));
  return done;
}

describe("the loop's start pass (row 025-52)", SLOW, () => {
  it("watches before the pass goes through; start says it went through; a wait queues behind it", async () => {
    const side = await loopOn(createRepo());
    try {
      held.armed = true;
      const start = side.loop.start();
      await side.loop.watching();
      await expect.poll(() => held.batches.length, { timeout: 20_000 }).toBe(1);
      // An edit made while the start pass waits: in no revision until a pass delivers it.
      writeFileSync(join(side.root, "src/late.ts"), "export const late = 1;\n");
      const before = side.revision();
      const wait = side.loop.reconcile();
      expect(await settled(start), "start waits for its pass").toBe(false);
      expect(await settled(wait), "a named wait's pass queues behind it").toBe(false);
      held.armed = false;
      held.batches.shift()?.go();
      expect(await start).toBe(true);
      for (const b of held.batches.splice(0)) b.go();
      await wait;
      expect(side.revision()).toBeGreaterThan(before);
    } finally {
      await side.close();
    }
    expect(side.errors).toEqual([]);
  });

  it("resolves start false when the pass fails for good, and watching still resolved", async () => {
    const side = await loopOn(createRepo());
    try {
      held.armed = true;
      const start = side.loop.start();
      await side.loop.watching();
      await expect.poll(() => held.batches.length, { timeout: 20_000 }).toBe(1);
      held.armed = false;
      held.batches.shift()?.fail(new Error("the start pass broke"));
      expect(await start).toBe(false);
      expect(side.errors.map((e) => e.message)).toEqual(["the start pass broke"]);
    } finally {
      await side.close();
    }
  });

  it("resolves start false when the loop closes while the pass waits", async () => {
    const side = await loopOn(createRepo());
    held.armed = true;
    const start = side.loop.start();
    await side.loop.watching();
    await expect.poll(() => held.batches.length, { timeout: 20_000 }).toBe(1);
    const closed = side.loop.close();
    held.armed = false;
    held.batches.shift()?.go();
    expect(await start).toBe(false);
    await closed;
    await side.close();
  });

  it("rejects watching as start when the scheduler's start fails", async () => {
    const side = await loopOn(createRepo());
    try {
      const failure = new Error("the baseline broke");
      vi.spyOn(side.loop.scheduler, "start").mockRejectedValueOnce(failure);
      const start = side.loop.start();
      await expect(side.loop.watching()).rejects.toBe(failure);
      await expect(start).rejects.toBe(failure);
    } finally {
      await side.close();
    }
  });
});
