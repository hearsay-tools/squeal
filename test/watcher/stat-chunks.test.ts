import { lstatSync, mkdirSync, renameSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { toAbsolute } from "../../src/core/fs/paths.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { WatcherBackend, WatchListener, WatchSpec } from "../../src/core/types/watcher.js";
import {
  type CandidateContext,
  candidatesForReconcile,
  candidatesFromHints,
} from "../../src/core/watcher/candidates.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { Exclusions } from "../../src/core/watcher/exclusions.js";
import { type LstatSyncFn, STAT_CHUNK_MS, StatChunks } from "../../src/core/watcher/stat-chunks.js";
import { SOCKET_TIMEOUT_MS } from "../../src/harness/shared/ensure.js";
import { BatchLog, delay, git, makeRepo, populateFiles, readFileStat } from "./helpers.js";

function makeSixFiles(root: AbsolutePath): RelativePath[] {
  const rels: RelativePath[] = [];
  for (let i = 0; i < 6; i++) {
    const rel = `src/f${i}.ts`;
    writeFileSync(join(root, rel), `export const f${i} = ${i};\n`);
    rels.push(rel);
  }
  return rels;
}

function baseContext(
  root: AbsolutePath,
  tracked: readonly RelativePath[],
  overrides: Partial<CandidateContext> = {},
): CandidateContext {
  return {
    root,
    exclusions: new Exclusions({ root, excluded: [], extraFiles: [] }),
    extraFiles: new Set(),
    trackedPaths: () => tracked,
    ...overrides,
  };
}

function advancingLstat(stepMs: number): {
  clock: () => number;
  lstatSync: LstatSyncFn;
  calls: () => number;
} {
  let now = 0;
  let count = 0;
  return {
    clock: () => now,
    lstatSync: (path) => {
      count += 1;
      now += stepMs;
      return lstatSync(path);
    },
    calls: () => count,
  };
}

describe("stat chunks (025-34)", () => {
  let cleanup = () => {};
  let feed: ChangeFeed | null = null;
  afterEach(async () => {
    await feed?.close();
    feed = null;
    cleanup();
    cleanup = () => {};
  });

  it("keeps STAT_CHUNK_MS at least 10x below the hook socket liveness timeout", () => {
    expect(STAT_CHUNK_MS * 10).toBeLessThanOrEqual(SOCKET_TIMEOUT_MS);
  });

  it("yields once the bound passed, not after a count", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const absPaths = rels.map((rel) => toAbsolute(repo.root, rel));

    // 6 calls * 1 ms = 6 ms (< 10 ms): zero yields.
    const fast = advancingLstat(1);
    const fastChunks = new StatChunks({ clock: fast.clock, lstatSync: fast.lstatSync });
    await fastChunks.statMany(absPaths);
    expect(fastChunks.yields).toBe(0);

    // 4 ms per call: crosses 10 ms after 3 calls (12 ms), then 3 remaining calls -> 1 yield.
    const medium = advancingLstat(4);
    const mediumChunks = new StatChunks({ clock: medium.clock, lstatSync: medium.lstatSync });
    await mediumChunks.statMany(absPaths);
    expect(mediumChunks.yields).toBe(1);

    // 5 ms per call: crosses 10 ms after 2 calls (10 ms) and 4 calls (10 ms) -> 2 yields.
    const slower = advancingLstat(5);
    const slowerChunks = new StatChunks({ clock: slower.clock, lstatSync: slower.lstatSync });
    await slowerChunks.statMany(absPaths);
    expect(slowerChunks.yields).toBe(2);

    // Verify the same clock-driven yield boundary inside candidatesForReconcile.
    const passFake = advancingLstat(4);
    let callsAtFirstImmediate = -1;
    setImmediate(() => {
      callsAtFirstImmediate = passFake.calls();
    });
    const result = await candidatesForReconcile(
      baseContext(repo.root, rels, { clock: passFake.clock, lstatSync: passFake.lstatSync }),
      [],
    );
    expect(callsAtFirstImmediate).toBe(3);
    expect(result.paths).toHaveLength(6);

    // Below the bound, candidatesForReconcile finishes on microtasks before the first setImmediate.
    const noYieldFake = advancingLstat(1);
    let callsWhenNoYield = -1;
    const probeDone = new Promise<void>((resolve) => {
      setImmediate(() => {
        callsWhenNoYield = noYieldFake.calls();
        resolve();
      });
    });
    await candidatesForReconcile(
      baseContext(repo.root, rels, { clock: noYieldFake.clock, lstatSync: noYieldFake.lstatSync }),
      [],
    );
    expect(callsWhenNoYield).toBe(-1);
    await probeDone;
    expect(callsWhenNoYield).toBe(6);
  });

  it("a file deleted between two chunks is absent in this pass", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const fake = advancingLstat(4);

    let callsAtUnlink = -1;
    setImmediate(() => {
      callsAtUnlink = fake.calls();
      unlinkSync(join(repo.root, "src/f5.ts"));
    });

    const result = await candidatesForReconcile(
      baseContext(repo.root, rels, { clock: fake.clock, lstatSync: fake.lstatSync }),
      [],
    );

    expect(callsAtUnlink).toBe(3);
    expect(result.paths.find((p) => p.path === "src/f5.ts")).toEqual({
      path: "src/f5.ts",
      stat: null,
    });
    expect(result.paths.find((p) => p.path === "src/f0.ts")?.stat).toEqual(
      readFileStat(join(repo.root, "src/f0.ts")),
    );
  });

  it("a file replaced between two chunks has its new stat", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const target = join(repo.root, "src/f5.ts");
    const oldStat = readFileStat(target);
    const fake = advancingLstat(4);

    let callsAtReplace = -1;
    let expectedNewStat = oldStat;
    setImmediate(() => {
      callsAtReplace = fake.calls();
      const tmp = join(repo.root, "src/f5.ts.tmp");
      writeFileSync(tmp, "export const f5 = 'replaced with a longer body';\n");
      renameSync(tmp, target);
      expectedNewStat = readFileStat(target);
    });

    const result = await candidatesForReconcile(
      baseContext(repo.root, rels, { clock: fake.clock, lstatSync: fake.lstatSync }),
      [],
    );

    expect(callsAtReplace).toBe(3);
    expect(expectedNewStat).not.toEqual(oldStat);
    expect(result.paths.find((p) => p.path === "src/f5.ts")).toEqual({
      path: "src/f5.ts",
      stat: expectedNewStat,
    });
  });

  it("a batch that arrives between chunks runs after the pass and both see the edit or the batch does", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const f0 = join(repo.root, "src/f0.ts");
    const f5 = join(repo.root, "src/f5.ts");
    const oldF0 = readFileStat(f0);
    const fake = advancingLstat(4);

    const order: string[] = [];
    let newF0 = oldF0;
    let newF5 = readFileStat(f5);
    let callsAtYield = -1;
    let queue: Promise<unknown> = Promise.resolve();

    let batchDone: Promise<Awaited<ReturnType<typeof candidatesFromHints>>> | undefined;
    setImmediate(() => {
      callsAtYield = fake.calls();
      order.push("between-chunks");
      // Edit both a file already stat'ed in chunk 1 (f0) and one waiting for chunk 2 (f5).
      writeFileSync(f0, "export const f0 = 'edited after chunk 1';\n");
      writeFileSync(f5, "export const f5 = 'edited before chunk 2';\n");
      newF0 = readFileStat(f0);
      newF5 = readFileStat(f5);
      // Queue the watch batch behind the running pass, matching Feed.enqueue serialization.
      batchDone = queue.then(async () => {
        order.push("batch-start");
        const hinted = await candidatesFromHints(baseContext(repo.root, rels), [f0, f5]);
        order.push("batch-end");
        return hinted;
      });
      queue = batchDone;
    });

    const passDone = queue.then(async () => {
      const reconciled = await candidatesForReconcile(
        baseContext(repo.root, rels, { clock: fake.clock, lstatSync: fake.lstatSync }),
        [],
      );
      order.push("pass-end");
      return reconciled;
    });
    queue = passDone;
    const passResult = await passDone;
    expect(batchDone).toBeDefined();
    const batchResult = await batchDone;

    expect(callsAtYield).toBe(3);
    expect(order).toEqual(["between-chunks", "pass-end", "batch-start", "batch-end"]);
    // Chunk-1 edit: pass saw the old stat; the watch batch after it sees the new stat.
    expect(passResult.paths.find((p) => p.path === "src/f0.ts")?.stat).toEqual(oldF0);
    expect(batchResult?.paths.find((p) => p.path === "src/f0.ts")?.stat).toEqual(newF0);
    // Chunk-2 edit: both the pass and the watch batch after it see the new stat.
    expect(passResult.paths.find((p) => p.path === "src/f5.ts")?.stat).toEqual(newF5);
    expect(batchResult?.paths.find((p) => p.path === "src/f5.ts")?.stat).toEqual(newF5);
  });

  it("a stop between chunks ends the pass and delivers nothing", async () => {
    // Part A: injected clock + lstatSync + stopped stops candidatesForReconcile at the yield.
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const fake = advancingLstat(4);
    let stopped = false;

    let callsAtStop = -1;
    setImmediate(() => {
      callsAtStop = fake.calls();
      stopped = true;
    });

    const partial = await candidatesForReconcile(
      baseContext(repo.root, rels, {
        clock: fake.clock,
        lstatSync: fake.lstatSync,
        stopped: () => stopped,
      }),
      [],
    );

    expect(callsAtStop).toBe(3);
    expect(fake.calls()).toBe(3);
    expect(partial.paths).toEqual([]);
    expect(partial.links.size).toBe(0);
    expect(partial.linkedDirs.size).toBe(0);

    // Part B: ChangeFeed passes () => this.closed and returns before linked.update when closed.
    const feedRepo = makeRepo();
    const prevCleanup = cleanup;
    cleanup = () => {
      prevCleanup();
      feedRepo.cleanup();
    };
    const extDir = join(dirname(feedRepo.root), "linked-target");
    mkdirSync(extDir, { recursive: true });
    writeFileSync(join(extDir, "inside.ts"), "export const inside = 1;\n");
    const tracked = ["src/a.ts", ...populateFiles(feedRepo.root, 6_000)];
    git(feedRepo.root, "add", ".");
    git(feedRepo.root, "commit", "-q", "-m", "many files");

    const watchedRoots: AbsolutePath[] = [];
    const stubBackend: WatcherBackend = {
      name: "chokidar",
      async watch(spec: WatchSpec, _listener: WatchListener) {
        watchedRoots.push(spec.root);
        return {
          async update() {},
          async close() {},
        };
      },
    };

    const log = new BatchLog();
    const errors: Error[] = [];
    let currentTracked = tracked;
    feed = createChangeFeed({
      root: feedRepo.root,
      backend: stubBackend,
      onBatch: log.push,
      onError: (err) => errors.push(err),
      trackedPaths: () => currentTracked,
      timings: { reconcileIntervalMs: 60_000 },
    });
    await feed.start();

    // Add a symlinked directory only before the second pass so linked.update would watch extDir.
    symlinkSync(extDir, join(feedRepo.root, "linked-dir"));
    currentTracked = [...tracked, "linked-dir"];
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
    const closedMidPass = !passEnded;
    await feed.close();
    await pass;

    expect(closedMidPass).toBe(true);
    expect(errors).toEqual([]);
    expect(log.batches).toHaveLength(batchesBefore);
    expect(feed.deliveredPass).toEqual(deliveredBefore);
    expect(watchedRoots).toEqual([feedRepo.root]);
  }, 30_000);

  it("a call slower than the bound sends the rest of the pass to the asynchronous lstat with the same answers", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const rels = makeSixFiles(repo.root);
    const extDir = join(dirname(repo.root), "ext-fallback");
    mkdirSync(extDir, { recursive: true });
    writeFileSync(join(extDir, "inside.ts"), "export const inside = 1;\n");
    symlinkSync(join(repo.root, "src/f0.ts"), join(repo.root, "src/link-to-file.ts"));
    symlinkSync(extDir, join(repo.root, "linked-dir"));
    mkdirSync(join(repo.root, "nested", ".git"), { recursive: true });
    writeFileSync(join(repo.root, "nested", "inner.ts"), "export const inner = 1;\n");

    const tracked: RelativePath[] = [
      ...rels,
      "src/missing.ts",
      "src/f0.ts/child.ts",
      "src/lib",
      "src/link-to-file.ts",
      "linked-dir",
      "nested/inner.ts",
    ];

    const baseline = await candidatesForReconcile(baseContext(repo.root, tracked), []);

    let now = 0;
    let syncCalls = 0;
    const slowReconcile = await candidatesForReconcile(
      baseContext(repo.root, tracked, {
        clock: () => now,
        lstatSync: (path) => {
          syncCalls += 1;
          // Second call exceeds STAT_CHUNK_MS: every remaining stat must use async lstat.
          now += syncCalls === 2 ? STAT_CHUNK_MS + 5 : 1;
          return lstatSync(path);
        },
      }),
      [],
    );

    expect(syncCalls).toBe(2);
    expect(slowReconcile).toEqual(baseline);

    // Same fallback behavior in candidatesFromHints (kept loop, walked files, and null re-stats).
    const hintAbs = [...rels, "src/missing.ts", "src/lib", "src/link-to-file.ts", "linked-dir"].map(
      (rel) => toAbsolute(repo.root, rel),
    );
    const hintBaseline = await candidatesFromHints(baseContext(repo.root, tracked), hintAbs);

    let hintNow = 0;
    let hintSyncCalls = 0;
    const slowHints = await candidatesFromHints(
      baseContext(repo.root, tracked, {
        clock: () => hintNow,
        lstatSync: (path) => {
          hintSyncCalls += 1;
          hintNow += hintSyncCalls === 2 ? STAT_CHUNK_MS + 5 : 1;
          return lstatSync(path);
        },
      }),
      hintAbs,
    );

    expect(hintSyncCalls).toBe(2);
    expect(slowHints).toEqual(hintBaseline);
  });
});
