import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { candidatesForReconcile } from "../../src/core/watcher/candidates.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { Exclusions } from "../../src/core/watcher/exclusions.js";
import { BatchLog, delay, git, makeRepo, populateFiles, readFileStat, waitFor } from "./helpers.js";

/**
 * Replaces one byte at `offset` through a shared `mmap`, matching
 * `research/probes/watcher-cpu/mmap-write.py`. Linux inotify does not report
 * mmap writes (`inotify(7)`). Fails (never skips) when `python3` is missing.
 */
function mmapWriteByte(file: string, offset: number, char: string): void {
  const script = [
    "import mmap, sys",
    "path, offset, char = sys.argv[1], int(sys.argv[2]), sys.argv[3].encode()",
    'with open(path, "r+b") as f:',
    "    m = mmap.mmap(f.fileno(), 0)",
    "    m[offset:offset + 1] = char",
    "    m.flush()",
    "    m.close()",
  ].join("\n");
  execFileSync("python3", ["-c", script, file, String(offset), char], {
    stdio: ["ignore", "pipe", "pipe"],
  });
}

describe("pass meanwhile cases: lost event, concurrent batch, close and responsiveness (025-33)", () => {
  let cleanup = () => {};
  let feed: ChangeFeed | null = null;
  afterEach(async () => {
    await feed?.close();
    feed = null;
    cleanup();
    cleanup = () => {};
  });

  it("lost event: a tracked file restored to committed bytes via shared mmap is delivered with its new stat on next reconcile", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rel = "src/a.ts";
    const abs = join(repo.root, rel);
    const committed = readFileSync(abs, "utf8");
    const digitOffset = committed.indexOf("1");
    expect(digitOffset).toBeGreaterThanOrEqual(0);

    const log = new BatchLog();
    const errors: Error[] = [];
    feed = createChangeFeed({
      root: repo.root,
      onBatch: log.push,
      onError: (error) => errors.push(error),
      trackedPaths: () => [rel],
      timings: { quietMs: 40, maxBatchMs: 120, reconcileIntervalMs: 60_000 },
    });
    await feed.start();

    // Edit the tracked file (same byte length so mmap can restore it in place), drain its watch
    // batch so it cannot arrive during the mmap window, and see the edit in a pass.
    const edited = `${committed.slice(0, digitOffset)}2${committed.slice(digitOffset + 1)}`;
    expect(Buffer.byteLength(edited)).toBe(Buffer.byteLength(committed));
    const batchesBeforeEdit = log.batches.length;
    writeFileSync(abs, edited);
    await waitFor(() =>
      log.batches
        .slice(batchesBeforeEdit)
        .some((b) => b.trigger === "watch" && b.paths.some((p) => p.path === rel)),
    );
    await feed.reconcile("interval");

    const afterEditBatch = log.batches.at(-1);
    const statAfterEdit = afterEditBatch?.paths.find((p) => p.path === rel)?.stat;
    expect(statAfterEdit).toEqual(readFileStat(abs));

    // Wait past filesystem coarse timestamp granularity before the mmap write.
    await delay(50);
    const batchesBeforeMmap = log.batches.length;

    // Restore committed bytes through shared mmap: inotify emits no event and git status is clean.
    mmapWriteByte(abs, digitOffset, "1");
    expect(readFileSync(abs, "utf8")).toBe(committed);
    expect(git(repo.root, "status", "--porcelain")).toBe("");
    const statAfterMmap = readFileStat(abs);
    expect(statAfterMmap).not.toEqual(statAfterEdit);

    // Give the watcher a debounce window to confirm no watch batch arrived for the mmap write.
    await delay(200);
    expect(log.batches).toHaveLength(batchesBeforeMmap);

    // Next reconcile must re-stat the tracked path and deliver its new stat.
    await feed.reconcile("interval");
    expect(errors).toEqual([]);
    const reconcileBatch = log.batches.at(-1);
    expect(reconcileBatch?.trigger).toBe("interval");
    expect(reconcileBatch?.paths.find((p) => p.path === rel)?.stat).toEqual(statAfterMmap);
  }, 30_000);

  it("batch during a pass: a write while a pass of many tracked paths runs is in the pass or the watch batch after it", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const tracked = ["src/a.ts", ...populateFiles(repo.root, 6_000)];
    git(repo.root, "add", ".");
    git(repo.root, "commit", "-q", "-m", "many tracked paths");

    const log = new BatchLog();
    const errors: Error[] = [];
    feed = createChangeFeed({
      root: repo.root,
      onBatch: log.push,
      onError: (error) => errors.push(error),
      trackedPaths: () => tracked,
      timings: { quietMs: 40, maxBatchMs: 120, reconcileIntervalMs: 60_000 },
    });
    await feed.start();

    const target = "src/a.ts";
    const targetAbs = join(repo.root, target);
    const batchesBefore = log.batches.length;
    const passesBefore = feed.passesStarted;

    // Start a pass and write while it is running.
    let passEnded = false;
    const pass = feed.reconcile("interval").finally(() => {
      passEnded = true;
    });
    while (feed.passesStarted === passesBefore) {
      await new Promise<void>((resolve) => setImmediate(resolve));
    }
    await delay(5);
    const wroteDuringPass = !passEnded;
    writeFileSync(targetAbs, "export const a = 42; // written during pass\n");
    const newStat = readFileStat(targetAbs);

    await pass;
    expect(wroteDuringPass).toBe(true);

    const hasNewStat = (): boolean =>
      log.batches
        .slice(batchesBefore)
        .some((batch) =>
          batch.paths.some(
            (p) =>
              p.path === target &&
              p.stat !== null &&
              p.stat.size === newStat.size &&
              p.stat.mtimeMs === newStat.mtimeMs,
          ),
        );

    await waitFor(hasNewStat, 5_000);
    expect(errors).toEqual([]);
    expect(hasNewStat()).toBe(true);
  }, 60_000);

  it("close during a pass: close() while a pass runs delivers nothing after it", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const tracked = ["src/a.ts", ...populateFiles(repo.root, 6_000)];
    git(repo.root, "add", ".");
    git(repo.root, "commit", "-q", "-m", "many tracked paths");

    const log = new BatchLog();
    const errors: Error[] = [];
    feed = createChangeFeed({
      root: repo.root,
      onBatch: log.push,
      onError: (error) => errors.push(error),
      trackedPaths: () => tracked,
      timings: { quietMs: 40, maxBatchMs: 120, reconcileIntervalMs: 60_000 },
    });
    await feed.start();

    const batchesBefore = log.batches.length;
    const deliveredBefore = feed.deliveredPass;
    const passesBefore = feed.passesStarted;

    let passEnded = false;
    const pass = feed.reconcile("interval").finally(() => {
      passEnded = true;
    });
    while (feed.passesStarted === passesBefore) {
      await new Promise<void>((resolve) => setImmediate(resolve));
    }
    await delay(5);
    const closedDuringPass = !passEnded;

    await feed.close();
    await pass;
    await delay(100);

    expect(closedDuringPass).toBe(true);
    expect(errors).toEqual([]);
    expect(log.batches).toHaveLength(batchesBefore);
    expect(feed.deliveredPass).toEqual(deliveredBefore);
  }, 60_000);

  it("responsive: a timer due 5 ms into a pass of 20,000 tracked paths fires before the pass ends", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const tracked = populateFiles(repo.root, 20_000);
    const ctx = {
      root: repo.root,
      exclusions: new Exclusions({ root: repo.root, excluded: [], extraFiles: [] }),
      extraFiles: new Set<string>(),
      trackedPaths: () => tracked,
    };

    let passFinished = false;
    let timerFiredBeforePassEnded = false;
    const timer = new Promise<void>((resolve) => {
      setTimeout(() => {
        timerFiredBeforePassEnded = !passFinished;
        resolve();
      }, 5);
    });

    const result = await candidatesForReconcile(ctx, []);
    passFinished = true;
    await timer;

    expect(result.paths).toHaveLength(20_000);
    expect(result.paths.every((p) => p.stat !== null)).toBe(true);
    expect(timerFiredBeforePassEnded).toBe(true);
  }, 60_000);
});
