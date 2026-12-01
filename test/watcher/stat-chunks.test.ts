import {
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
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
    // 6 tracked files plus 1 cached `src/.git` probe, all below STAT_CHUNK_MS (7 ms < 10 ms).
    expect(callsWhenNoYield).toBe(7);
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
    const slowFile = join(repo.root, "src/f1.ts");
    const slowReconcile = await candidatesForReconcile(
      baseContext(repo.root, tracked, {
        clock: () => now,
        lstatSync: (path) => {
          syncCalls += 1;
          // Slow candidate-file stat exceeds STAT_CHUNK_MS: every remaining stat must use async.
          now += path === slowFile ? STAT_CHUNK_MS + 5 : 1;
          return lstatSync(path);
        },
      }),
      [],
    );

    // f0.ts (1), src/.git (2), f1.ts (3, slow -> triggers fallback); remaining paths + linked files run async.
    expect(syncCalls).toBe(3);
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
          hintNow += path === slowFile ? STAT_CHUNK_MS + 5 : 1;
          return lstatSync(path);
        },
      }),
      hintAbs,
    );

    expect(hintSyncCalls).toBeLessThan(hintAbs.length + 5);
    expect(slowHints).toEqual(hintBaseline);
  });

  it("a .git created between the hint filter and the directory walk keeps the first answer", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    let created = false;
    const ctx = baseContext(repo.root, [], {
      trackedPaths: () => {
        if (!created) {
          created = true;
          mkdirSync(join(repo.root, "src", ".git"));
        }
        return [];
      },
    });

    const result = await candidatesFromHints(ctx, [
      toAbsolute(repo.root, "src/a.ts"),
      toAbsolute(repo.root, "src"),
    ]);

    expect(created).toBe(true);
    expect(result.paths).toEqual([
      { path: "src/a.ts", stat: readFileStat(join(repo.root, "src/a.ts")) },
      { path: "src/lib/b.ts", stat: readFileStat(join(repo.root, "src/lib/b.ts")) },
    ]);
    expect(result.ignoredDirs).toEqual([]);
    expect(result.linkedDirs).toEqual([]);
  });

  it("a .git created between the stat loop and the linked-directory walk keeps the first answer", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const extDir = join(dirname(repo.root), "linked-memo-target");
    mkdirSync(join(extDir, "sub"), { recursive: true });
    writeFileSync(join(extDir, "sub", "keep.ts"), "export const keep = 1;\n");
    writeFileSync(join(extDir, "sub", "extra.ts"), "export const extra = 2;\n");
    symlinkSync(extDir, join(repo.root, "linked-dir"));
    writeFileSync(join(repo.root, "src", "z.ts"), "export const z = 3;\n");

    const triggerPath = join(repo.root, "src", "z.ts");
    let created = false;
    const tracked: RelativePath[] = ["linked-dir", "linked-dir/sub/keep.ts", "src/z.ts"];
    const result = await candidatesForReconcile(
      baseContext(repo.root, tracked, {
        lstatSync: (path) => {
          // After `linked-dir/sub` was cached false in the stat loop, create `.git` before linked walk.
          if (path === triggerPath && !created) {
            created = true;
            mkdirSync(join(extDir, "sub", ".git"));
          }
          return lstatSync(path);
        },
      }),
      [],
    );

    expect(created).toBe(true);
    expect(result.paths).toEqual([
      { path: "linked-dir", stat: readFileStat(join(repo.root, "linked-dir")) },
      {
        path: "linked-dir/sub/extra.ts",
        stat: readFileStat(join(repo.root, "linked-dir", "sub", "extra.ts")),
      },
      {
        path: "linked-dir/sub/keep.ts",
        stat: readFileStat(join(repo.root, "linked-dir", "sub", "keep.ts")),
      },
      { path: "src/z.ts", stat: readFileStat(join(repo.root, "src", "z.ts")) },
    ]);
    expect(result.linkedDirs).toEqual(new Map([["linked-dir", extDir]]));
  });

  it("a .git created after a fallback to async keeps the first answer", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    writeFileSync(join(repo.root, "src", "slow.ts"), "export const slow = 1;\n");
    const slowPath = join(repo.root, "src", "slow.ts");

    let now = 0;
    let created = false;
    let syncCalls = 0;
    const tracked: RelativePath[] = ["src/a.ts", "src/slow.ts", "src/lib/b.ts"];
    const result = await candidatesForReconcile(
      baseContext(repo.root, tracked, {
        clock: () => now,
        lstatSync: (path) => {
          syncCalls += 1;
          if (path === slowPath) {
            now += STAT_CHUNK_MS + 5;
            if (!created) {
              created = true;
              mkdirSync(join(repo.root, "src", ".git"));
            }
          } else {
            now += 1;
          }
          return lstatSync(path);
        },
      }),
      [],
    );

    expect(created).toBe(true);
    // Only src/a.ts, src/.git, and src/slow.ts ran synchronously; src/lib/b.ts ran async and kept src -> false.
    expect(syncCalls).toBe(3);
    expect(result.paths).toEqual([
      { path: "src/a.ts", stat: readFileStat(join(repo.root, "src/a.ts")) },
      { path: "src/lib/b.ts", stat: readFileStat(join(repo.root, "src/lib/b.ts")) },
      { path: "src/slow.ts", stat: readFileStat(join(repo.root, "src/slow.ts")) },
    ]);
  });

  it("a slow .git read sends the rest of the pass to async", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    mkdirSync(join(repo.root, "deep", "a", "b"), { recursive: true });
    writeFileSync(join(repo.root, "deep", "a", "b", "one.ts"), "export const one = 1;\n");
    writeFileSync(join(repo.root, "two.ts"), "export const two = 2;\n");

    let now = 0;
    let syncGitCalls = 0;
    const syncFileAt: number[] = [];
    let clockAtFirstImmediate = -1;
    setImmediate(() => {
      clockAtFirstImmediate = now;
    });

    const result = await candidatesForReconcile(
      baseContext(repo.root, ["deep/a/b/one.ts", "two.ts"], {
        clock: () => now,
        lstatSync: (path) => {
          if (path.endsWith("/.git")) {
            syncGitCalls += 1;
            now += STAT_CHUNK_MS + 1;
          } else {
            syncFileAt.push(now);
          }
          return lstatSync(path);
        },
      }),
      [],
    );

    // One sync file stat (`deep/a/b/one.ts`) and one slow `.git` read (`deep/a/b/.git`) only;
    // remaining ancestors (`deep/a`, `deep`) and `two.ts` run asynchronously.
    expect(syncFileAt).toEqual([0]);
    expect(syncGitCalls).toBe(1);
    expect(clockAtFirstImmediate).toBe(STAT_CHUNK_MS + 1);
    expect(result.paths).toEqual([
      { path: "deep/a/b/one.ts", stat: readFileStat(join(repo.root, "deep/a/b/one.ts")) },
      { path: "two.ts", stat: readFileStat(join(repo.root, "two.ts")) },
    ]);
  });

  it("ancestor .git reads under the bound whose sum passes it yield before the next read", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    mkdirSync(join(repo.root, "deep", "a", "b", "c"), { recursive: true });
    writeFileSync(join(repo.root, "deep", "a", "b", "c", "one.ts"), "export const one = 1;\n");

    let now = 0;
    let gitCalls = 0;
    let gitCallsAtFirstImmediate = -1;
    setImmediate(() => {
      gitCallsAtFirstImmediate = gitCalls;
    });

    const result = await candidatesForReconcile(
      baseContext(repo.root, ["deep/a/b/c/one.ts"], {
        clock: () => now,
        lstatSync: (path) => {
          if (path.endsWith("/.git")) {
            gitCalls += 1;
            now += 4;
          }
          return lstatSync(path);
        },
      }),
      [],
    );

    // 3 ancestor reads * 4 ms = 12 ms >= 10 ms -> yields before the 4th ancestor `deep/.git`;
    // each call is under the bound (4 <= 10), so all 4 stay synchronous without falling back.
    expect(gitCallsAtFirstImmediate).toBe(3);
    expect(gitCalls).toBe(4);
    expect(result.paths).toEqual([
      { path: "deep/a/b/c/one.ts", stat: readFileStat(join(repo.root, "deep/a/b/c/one.ts")) },
    ]);
  });

  it("a stop at an ancestor yield ends the pass and delivers nothing", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    mkdirSync(join(repo.root, "deep", "a", "b", "c"), { recursive: true });
    writeFileSync(join(repo.root, "deep", "a", "b", "c", "one.ts"), "export const one = 1;\n");
    writeFileSync(join(repo.root, "two.ts"), "export const two = 2;\n");

    let now = 0;
    let gitCalls = 0;
    let fileCalls = 0;
    let stopped = false;
    let gitCallsAtStop = -1;
    setImmediate(() => {
      gitCallsAtStop = gitCalls;
      stopped = true;
    });

    const result = await candidatesForReconcile(
      baseContext(repo.root, ["deep/a/b/c/one.ts", "two.ts"], {
        clock: () => now,
        stopped: () => stopped,
        lstatSync: (path) => {
          if (path.endsWith("/.git")) {
            gitCalls += 1;
            now += 4;
          } else {
            fileCalls += 1;
          }
          return lstatSync(path);
        },
      }),
      [],
    );

    // Stopped at the yield after 3 ancestor reads: 4th ancestor (`deep/.git`) and `two.ts` never run.
    expect(gitCallsAtStop).toBe(3);
    expect(gitCalls).toBe(3);
    expect(fileCalls).toBe(1);
    expect(result.paths).toEqual([]);
    expect(result.links.size).toBe(0);
    expect(result.linkedDirs.size).toBe(0);
  });

  it("the review r2 reproducer: an all-extra hint deep/a/b/one.ts at 3 ms per call yields before the file stat", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    mkdirSync(join(repo.root, "deep", "a", "b"), { recursive: true });
    const fileAbs = join(repo.root, "deep", "a", "b", "one.ts");
    writeFileSync(fileAbs, "export const one = 1;\n");

    let now = 0;
    let immediateFired = false;
    setImmediate(() => {
      immediateFired = true;
    });

    const calls: { rel: string; at: number; beforeImmediate: boolean }[] = [];
    const ctx = baseContext(repo.root, [], {
      extraFiles: new Set(["deep/a/b/one.ts"]),
      clock: () => now,
      lstatSync: (path) => {
        calls.push({
          rel: path.slice(repo.root.length + 1),
          at: now,
          beforeImmediate: !immediateFired,
        });
        now += 3;
        return lstatSync(path);
      },
    });

    const result = await candidatesFromHints(ctx, [fileAbs]);

    expect(immediateFired).toBe(true);
    expect(calls).toEqual([
      { rel: "deep/a/b/one.ts/.git", at: 0, beforeImmediate: true },
      { rel: "deep/a/b/.git", at: 3, beforeImmediate: true },
      { rel: "deep/a/.git", at: 6, beforeImmediate: true },
      { rel: "deep/.git", at: 9, beforeImmediate: true },
      { rel: "deep/a/b/one.ts", at: 12, beforeImmediate: false },
    ]);
    expect(result.paths).toEqual([{ path: "deep/a/b/one.ts", stat: readFileStat(fileAbs) }]);
  });

  it("phases each under the bound that together pass it yield at the bound", async () => {
    // Part A: full pass — phase 1 (stat loop) spends 9 ms (< 10 ms), then phase 2 (linked-file
    // statMany) crosses 10 ms on its first 3 ms call and yields before its second file.
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const extDir = join(dirname(repo.root), "cross-phase-linked");
    mkdirSync(extDir, { recursive: true });
    writeFileSync(join(extDir, "a.ts"), "export const a = 1;\n");
    writeFileSync(join(extDir, "b.ts"), "export const b = 2;\n");
    symlinkSync(extDir, join(repo.root, "linked-dir"));

    let passNow = 0;
    let phase2YieldFired = false;
    let phase2SecondSawYield = false;
    let phase2LinkedSeen = 0;
    const passResult = await candidatesForReconcile(
      baseContext(repo.root, ["linked-dir", "src/a.ts"], {
        clock: () => passNow,
        lstatSync: (path) => {
          const isLinkedFile =
            path.endsWith("/linked-dir/a.ts") || path.endsWith("/linked-dir/b.ts");
          if (isLinkedFile) {
            phase2LinkedSeen += 1;
            if (phase2LinkedSeen === 1) {
              // Phase 1 spent 9 ms (linked-dir, src/a.ts, src/.git); this call crosses 10 ms -> 12 ms.
              setImmediate(() => {
                phase2YieldFired = true;
              });
            } else if (phase2LinkedSeen === 2) {
              phase2SecondSawYield = phase2YieldFired;
            }
          }
          passNow += 3;
          return lstatSync(path);
        },
      }),
      [],
    );

    expect(phase2LinkedSeen).toBe(2);
    expect(phase2SecondSawYield).toBe(true);
    expect(passResult.paths.map((p) => p.path)).toEqual([
      "linked-dir",
      "linked-dir/a.ts",
      "linked-dir/b.ts",
      "src/a.ts",
    ]);

    // Part B: watch batch — phase 1 (filterNestedHints) spends 8 ms (< 10 ms) across a real
    // `git check-ignore`, then phase 2 (classifyKeptHints) crosses 10 ms on its first 2 ms call
    // and yields before its second file stat.
    writeFileSync(join(repo.root, "src/f0.ts"), "export const f0 = 0;\n");
    writeFileSync(join(repo.root, "src/f1.ts"), "export const f1 = 1;\n");

    let hintNow = 0;
    let hintYieldFired = false;
    let secondHintSawYield = false;
    const hintFileA = join(repo.root, "src/a.ts");
    const hintFile0 = join(repo.root, "src/f0.ts");
    const hintFile1 = join(repo.root, "src/f1.ts");
    const hintResult = await candidatesFromHints(
      baseContext(repo.root, [], {
        clock: () => hintNow,
        lstatSync: (path) => {
          if (path === hintFileA) {
            // Phase 1 spent 8 ms (4 `.git` probes * 2 ms); this 2 ms file stat reaches 10 ms.
            setImmediate(() => {
              hintYieldFired = true;
            });
          } else if (path === hintFile0) {
            secondHintSawYield = hintYieldFired;
          }
          hintNow += 2;
          return lstatSync(path);
        },
      }),
      [hintFileA, hintFile0, hintFile1],
    );

    expect(secondHintSawYield).toBe(true);
    expect(hintResult.paths.map((p) => p.path)).toEqual(["src/a.ts", "src/f0.ts", "src/f1.ts"]);
  });

  it("an await that returns at once between phases does not restart the clock", async () => {
    const repo = makeRepo();
    cleanup = repo.cleanup;
    const f0 = join(repo.root, "src/f0.ts");
    const fA = join(repo.root, "src/a.ts");
    writeFileSync(f0, "export const f0 = 0;\n");

    let now = 0;
    let immediateFired = false;
    setImmediate(() => {
      immediateFired = true;
    });

    const calls: { rel: string; at: number; beforeImmediate: boolean }[] = [];
    // Both hints are extra files so `checkIgnored` receives `[]` and resolves via microtask.
    const ctx = baseContext(repo.root, [], {
      extraFiles: new Set(["src/a.ts", "src/f0.ts"]),
      clock: () => now,
      lstatSync: (path) => {
        calls.push({
          rel: path.slice(repo.root.length + 1),
          at: now,
          beforeImmediate: !immediateFired,
        });
        now += 3;
        return lstatSync(path);
      },
    });

    await candidatesFromHints(ctx, [fA, f0]);

    // Phase 1 spends 9 ms (at 0, 3, 6 -> now = 9 < 10). Empty `checkIgnored` does not reset the
    // clock, so phase 2's first stat runs at 9 -> 12 (>= 10) and yields before `src/f0.ts` at 12.
    expect(calls).toEqual([
      { rel: "src/a.ts/.git", at: 0, beforeImmediate: true },
      { rel: "src/.git", at: 3, beforeImmediate: true },
      { rel: "src/f0.ts/.git", at: 6, beforeImmediate: true },
      { rel: "src/a.ts", at: 9, beforeImmediate: true },
      { rel: "src/f0.ts", at: 12, beforeImmediate: false },
    ]);
  });

  it("chunkStart is assigned only in StatChunks constructor and yieldTurn, with no resetChunk method", () => {
    const watcherDir = fileURLToPath(new URL("../../src/core/watcher/", import.meta.url));
    const tsFiles = readdirSync(watcherDir).filter((name) => name.endsWith(".ts"));
    expect(tsFiles.length).toBeGreaterThan(0);

    for (const file of tsFiles) {
      const source = readFileSync(join(watcherDir, file), "utf8");
      expect(source, `${file} must not declare or call resetChunk`).not.toMatch(/\bresetChunk\b/);
      const matches = [...source.matchAll(/\bchunkStart\s*=/g)];
      if (file !== "stat-chunks.ts") {
        expect(matches, `${file} must not assign chunkStart`).toHaveLength(0);
        continue;
      }
      expect(matches).toHaveLength(2);
      const constructorIdx = source.indexOf("constructor(");
      const yieldTurnIdx = source.indexOf("async yieldTurn(");
      expect(constructorIdx).toBeGreaterThan(-1);
      expect(yieldTurnIdx).toBeGreaterThan(constructorIdx);
      const [first, second] = matches;
      expect(first?.index).toBeGreaterThan(constructorIdx);
      expect(first?.index).toBeLessThan(yieldTurnIdx);
      expect(second?.index).toBeGreaterThan(yieldTurnIdx);
    }
  });
});
