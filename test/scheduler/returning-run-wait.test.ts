import { appendFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { fileEntry } from "../../src/cli/named-file-lines.js";
import { createPermitPool, type PoolLease } from "../../src/core/capacity/pool.js";
import { daemonLiveness } from "../../src/core/presence/heartbeat.js";
import { gateText, poolWaitMetaKey } from "../../src/core/scheduler/pool-wait.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import { timeText } from "../../src/core/text.js";
import type { EpochMs } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { LocalPermits } from "../../src/core/types/runner.js";
import type { PoolWait } from "../../src/core/types/standing.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { onCleanUp, SLOW } from "./cleanup.js";
import { createRepo, openRepoStore } from "./repo.js";
import { liveDaemon } from "./store-wait.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Row 026-94 (spec 026 `research/run-placement.md`, slice 5; spec 021 D18,
 * row 021-21): a background tier's run that went to the remote gave its
 * local permits back (`LocalPermits.away`). When it comes back to run here
 * (`whenLost: "local"`) it waits for them again (`LocalPermits.back`), and
 * while the pool refuses, status reads its files as running. Here the
 * scheduler, its pool, its store and status are real; the run does what the
 * remote lane does with the permits (`admitRun` gives them back, `runHere`
 * waits for them again), and another daemon holds every permit meanwhile.
 */

describe("a background run back from the remote that waits for CPU (row 026-94)", SLOW, () => {
  it("records the wait under the run's key and says so on every file's running line", async () => {
    const dir = join(mkdtempSync(join(tmpdir(), "squeal-returning-run-")), "squeal-uid");
    onTestFinished(() => rmSync(join(dir, ".."), { recursive: true, force: true }));
    const repo = createRepo("basic");
    const store = openRepoStore(repo.commonDir);
    const h = await openHarness(repo.main, store, repo.commonDir, {
      tierSize: 4,
      backlogTierSize: 50,
      capacity: { dir, hostSlots: 4 },
      policy: RUN_MISSING,
    });
    // Another daemon on this machine, which takes every permit the run gave back.
    const other = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: "other-daemon" },
      hostSlots: 4,
      cores: null,
    });
    onTestFinished(() => other.close());
    const back: {
      runId: string;
      beforeBack: EpochMs;
      files: readonly TestFileRef[];
      permits: LocalPermits;
      held: PoolLease | null;
      workers?: number | null;
    }[] = [];
    await h.scheduler.start();
    liveDaemon(store, h.worktreeId, repo.main, repo.commonDir);
    // The baseline first: the daemon's first tier in a lane reads with a yield note of its own.
    await h.quiet();
    h.gate.before = async (files, options) => {
      if (options.permits === undefined || back.length > 0) return;
      // The remote admission: the run's local permits go back (`admitRun`).
      options.permits.away();
      const held = other.acquire(4, "fast", 1, "checkpoint");
      const entry: (typeof back)[number] = {
        runId: options.runId,
        beforeBack: Date.now() as EpochMs,
        files,
        permits: options.permits,
        held,
      };
      back.push(entry);
      // The remote is lost and the tier runs here: it waits for permits again (`runHere`).
      entry.workers = await options.permits.back(options.signal);
    };
    onCleanUp(() => back[0]?.held?.release());
    appendFileSync(join(h.root, "vitest.config.ts"), "// environment change\n");
    await h.batch("vitest.config.ts");
    await until(() => back.length > 0);
    const [run] = back as [(typeof back)[number]];
    expect(run.held?.grant).toBe(4);
    // Two looks of the daemon (2 s apart) refused: the run still waits for CPU.
    await delay(2_500);
    expect(run.workers).toBeUndefined();

    const now = Date.now() as EpochMs;
    const liveness = daemonLiveness(store.worktrees.get(h.worktreeId)?.daemon ?? null, now);
    const named = readNamedFiles(store, h.worktreeId, repo.main as never, run.files, liveness, now);
    const [first] = named;
    if (first?.standing?.kind !== "running") throw new Error(JSON.stringify(first));
    const since = first.standing.since;
    const count = run.files.length;
    expect(count).toBeGreaterThan(1);

    const raw = store.meta.get(poolWaitMetaKey(h.worktreeId));
    expect(raw).not.toBeNull();
    const row = JSON.parse(raw as string) as { at: number; lanes: Record<string, PoolWait> };
    const key = `run:${run.runId}`;
    expect(Object.keys(row.lanes)).toEqual([key]);
    expect(row.lanes.vitest).toBeUndefined();
    const pool = row.lanes[key];
    expect(pool).toBeDefined();
    if (pool === undefined) throw new Error("missing run pool wait");
    expect(pool.since).toBeGreaterThanOrEqual(run.beforeBack);
    expect(pool.since).toBeLessThanOrEqual(now);
    expect(pool.hostSlots).toBe(4);
    expect(pool.grants).toBe(4);

    for (const file of named) {
      expect(file.standing).toEqual({
        kind: "running",
        lane: "vitest",
        since,
        files: count,
        pool,
      });
      expect(fileEntry(file, "squeal").reason).toBe(
        `in the vitest tier of ${count} test files running since ${timeText(since ?? 0)}; back from the remote, waiting for CPU since ${timeText(pool.since)}: the host is busy (${gateText(pool)}); the daemon asks again every 2 s`,
      );
    }

    run.held?.release();
    await h.quiet({ through: ["pump"] });
    expect(run.workers).toBeGreaterThanOrEqual(1);
    expect(store.meta.get(poolWaitMetaKey(h.worktreeId))).toBeNull();
  });
});

async function until(done: () => boolean, ms = 60_000): Promise<void> {
  const end = Date.now() + ms;
  while (!done()) {
    if (Date.now() > end) throw new Error("until: not met");
    await delay(20);
  }
}
