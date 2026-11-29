import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { readDaemonNotes } from "../../src/core/notes.js";
import { createPoolRouter } from "../../src/core/runner-host/remote/pool-router.js";
import type { RemoteStack } from "../../src/core/runner-host/remote/pools.js";
import { claimSlot, releaseSlot } from "../../src/core/runner-host/remote/slot-lease.js";
import { REMOTE_SUMMARY_TOPIC } from "../../src/core/runner-host/remote/summary.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { POLICY } from "../runner-host/fake-channel.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Review 0.1.673 B1 and N1 (row 026-54, spec 026 D21.3, D21.4): the real
 * pool router under the real scheduler, a stack of one `local` pool whose
 * one lease another worktree holds. While it waits, no request completes
 * over the unlisted ledger: `run --all` (also `--fast` and forced), a
 * group run and `retry` are refused at once naming the wait, and the full
 * suite is owed; once the holder lets the lease go, the timer's walk binds
 * and the owed request runs over the listed files, with no new edit.
 * Overlapping wakes (an edit, named reads, explicit requests and the
 * timer's walks) share the walks, record no runner failure and consume
 * no owed work. A stack bound with no test file still completes.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-lease-wait-router-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const STACK: RemoteStack = {
  pools: [{ name: "local", provider: "local", maxLeases: 1 }],
  start: "on-demand",
  whenFull: "wait",
};
const WAIT = "stack dormant: waiting for lease: local 1/1";

/** The registry of a test's own state home, with the other worktree's lease of `local`. */
async function heldRegistry() {
  const dir = mkdtempSync(join(scratch, "xdg-"));
  mkdirSync(join(dir, "config"), { recursive: true });
  const env = { XDG_STATE_HOME: join(dir, "state"), XDG_CONFIG_HOME: join(dir, "config") };
  const holder = {
    pool: "local",
    repositoryKey: "/repo",
    worktreeId: "other-worktree" as WorktreeId,
    worktreeRoot: "/repo-other" as AbsolutePath,
  };
  const at = () => Date.now() as EpochMs;
  const claim = await claimSlot(holder, {
    env,
    at: at(),
    daemonLive: () => "alive",
    maxLeases: () => 1,
  });
  if (claim.kind !== "held") throw new Error(`not held: ${claim.kind}`);
  const key = { provider: claim.slot.provider, id: claim.slot.id };
  return {
    env,
    /** The other worktree's daemon exits. */
    free: () =>
      releaseSlot(
        key,
        { worktreeId: holder.worktreeId, scope: claim.slot.scope ?? "" },
        { env, at: at() },
      ),
  };
}

/** `runner` as the daemon's `vitest` member, each keying call counted. */
function counted(runner: CatchUpRunner, counts: Map<string, number>): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        if (typeof key === "string") counts.set(key, (counts.get(key) ?? 0) + 1);
        return value.apply(target, args) as unknown;
      };
    },
  }) as RunnerAdapter;
}

async function waitingSide(files: readonly CatchUpFile[] = FILES) {
  const registry = await heldRegistry();
  const repo = catchUpRepo(files, ["docs/foo.md"]);
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [{ name: "unit", runner: "vitest", at: "edit" }] }),
  };
  const gate = new RunnerGate(() => policy);
  const summaries: string[] = [];
  const router = createPoolRouter({
    options: {
      root: repo.main as AbsolutePath,
      commonDir: join(repo.main, ".git") as AbsolutePath,
      version: "0.0.0-test",
      launch: undefined,
      policy: () => policy,
      note: () => {},
      lastNote: () => undefined,
      log: () => {},
      env: registry.env,
      daemonLive: () => "alive",
      leaseRetryMs: 20,
      onBound: () => gate.remoteBound(),
    },
    say: (text, topic) => {
      if (topic === REMOTE_SUMMARY_TOPIC) summaries.push(text);
    },
    key: "/repo",
    stack: STACK,
    label: "stack local",
    poolRemote: () => {
      throw new Error("a local pool has no remote");
    },
  });
  gate.attachRemote(router);
  const counts = new Map<string, number>();
  const runner = new CatchUpRunner(files);
  const side = catchUpSide(repo, repo.main, {
    files,
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          router.wrap({
            runner: "vitest",
            local: counted(runner, counts),
            start: { options: { childEnv: {} }, policy: () => POLICY },
          }),
        ],
        [],
        gate,
      ),
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  const exit = async () => {
    router.beginExit();
    await router.release();
  };
  return { side, counts, gate, summaries, registry, exit };
}

const runnerFailures = (side: Awaited<ReturnType<typeof waitingSide>>["side"]) =>
  readDaemonNotes(side.store, side.worktreeId)
    .map((note) => note.text)
    .filter((text) => text.startsWith("runner "));

describe("requests while a stack waits for a lease, under the real router (review 0.1.673)", {
  timeout: 60_000,
}, () => {
  it("B1: run --all is refused at once naming the wait, completes nothing, and runs once the lease is free", async () => {
    const { side, counts, summaries, registry, exit } = await waitingSide();
    try {
      await side.edit("watch", "src/core.ts");
      await side.rest();
      expect(summaries.at(-1)).toBe(WAIT);

      for (const request of [{}, { force: true }, { lane: "fast" as const }]) {
        await expect(side.scheduler.requestFullSuite(request)).rejects.toThrow(
          `remote ${WAIT}; the request runs once a lease is claimed`,
        );
      }
      await expect(side.scheduler.requestGroup("unit")).rejects.toThrow(/waiting for lease/);
      await expect(side.scheduler.requestRetries()).rejects.toThrow(/waiting for lease/);
      await side.rest();
      expect(
        side.store.checkpoints.lastCompletedFull(side.worktreeId),
        "no false completion",
      ).toBeNull();
      expect(side.store.testFileKeys.list(side.worktreeId), "nothing listed").toEqual([]);
      expect(counts.get("testFiles") ?? 0, "no runner listing").toBe(0);
      expect(runnerFailures(side)).toEqual([]);

      // The other worktree exits: the timer binds, the owed baseline and run --all run with no new edit.
      await registry.free();
      await expect
        .poll(() => side.store.checkpoints.lastCompletedFull(side.worktreeId)?.testFiles.length, {
          timeout: 20_000,
        })
        .toBe(2);
      expect(summaries.at(-1)).toBe("pool local: runs are here (lease 1 of 1)");
      await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
    } finally {
      await exit();
    }
  });

  it("N1: overlapping wakes share the walks, record no runner failure and consume no owed work", async () => {
    const { side, counts, registry, exit } = await waitingSide();
    try {
      const asks: Promise<unknown>[] = [];
      for (let i = 0; i < 5; i++) {
        asks.push(side.edit("watch", i % 2 === 0 ? "src/core.ts" : "src/other.ts"));
        asks.push(side.scheduler.readers?.(["src/core.ts"], "wait") ?? Promise.resolve());
        asks.push(side.scheduler.requestFullSuite().catch((error: unknown) => String(error)));
        side.scheduler.nudge();
        await new Promise((resolve) => setTimeout(resolve, 15));
      }
      const answers = await Promise.all(asks);
      await side.rest();
      expect(
        answers.filter((a) => typeof a === "string" && /waiting for lease/.test(a)),
      ).toHaveLength(5);
      expect(runnerFailures(side), "no call refused for the wait is a runner failure").toEqual([]);
      expect(counts.get("testFiles") ?? 0).toBe(0);
      expect(side.store.checkpoints.lastCompletedFull(side.worktreeId)).toBeNull();

      await registry.free();
      await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
      await expect
        .poll(() => side.store.checkpoints.lastCompletedFull(side.worktreeId)?.testFiles.length, {
          timeout: 20_000,
        })
        .toBe(2);
    } finally {
      await exit();
    }
  });

  it("a stack bound with no test file still completes its full suite", async () => {
    const { side, registry, exit } = await waitingSide([]);
    try {
      await registry.free();
      const checkpoint = await side.scheduler.requestFullSuite();
      await side.rest();
      expect(checkpoint.testFiles).toEqual([]);
      await expect
        .poll(() => side.store.checkpoints.lastCompletedFull(side.worktreeId)?.id, {
          timeout: 20_000,
        })
        .toBe(checkpoint.id);
    } finally {
      await exit();
    }
  });
});
