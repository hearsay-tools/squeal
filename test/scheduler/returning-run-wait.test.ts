import { appendFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { fileEntry } from "../../src/cli/named-file-lines.js";
import { createPermitPool, type PoolLease } from "../../src/core/capacity/pool.js";
import { daemonLiveness } from "../../src/core/presence/heartbeat.js";
import { poolWaitMetaKey } from "../../src/core/scheduler/pool-wait.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import { timeText } from "../../src/core/text.js";
import type { EpochMs } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { LocalPermits } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { SLOW } from "./cleanup.js";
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
  it("reads as running while the pool refuses it: no wait row, no word of the wait", async () => {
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
      const entry: (typeof back)[number] = {
        files,
        permits: options.permits,
        held: other.acquire(4, "fast", 1, "checkpoint"),
      };
      back.push(entry);
      // The remote is lost and the tier runs here: it waits for permits again (`runHere`).
      entry.workers = await options.permits.back(options.signal);
    };
    onTestFinished(() => back[0]?.held?.release());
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
    // Today's line: the tier reads as running, with nothing of its wait for CPU.
    for (const file of named) {
      expect(file.standing).toEqual({ kind: "running", lane: "vitest", since, files: count });
      expect(fileEntry(file, "squeal").reason).toBe(
        `in the vitest tier of ${count} test files running since ${timeText(since ?? 0)}`,
      );
    }
    // And nothing is recorded: the wait row status reads does not exist.
    expect(store.meta.get(poolWaitMetaKey(h.worktreeId))).toBeNull();

    run.held?.release();
    await h.quiet({ through: ["pump"] });
    expect(run.workers).toBeGreaterThanOrEqual(1);
  });
});

async function until(done: () => boolean, ms = 60_000): Promise<void> {
  const end = Date.now() + ms;
  while (!done()) {
    if (Date.now() > end) throw new Error("until: not met");
    await delay(20);
  }
}
