import { mkdirSync, watch as nodeWatch, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type {
  CandidateBatch,
  WatcherBackend,
  WatchListener,
  WatchOptions,
  WatchSpec,
  WatchSubscription,
} from "../../src/core/types/watcher.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { createDirBackend, type DirWatchHandle } from "../../src/core/watcher/dir-backend.js";
import { delay, makeRepo, waitFor } from "./helpers.js";

describe("ChangeFeed stop during start (spec 025 Wave 9)", () => {
  let root: string;
  let cleanup: () => void;
  let feed: ChangeFeed | null;

  beforeEach(() => {
    ({ root, cleanup } = makeRepo());
    feed = null;
  });
  afterEach(async () => {
    await feed?.close();
    cleanup();
  });

  it("a stop during the start scan leaves no watch open and delivers nothing", async () => {
    for (let i = 0; i < 12; i++) {
      mkdirSync(join(root, "src", `sub${i}`), { recursive: true });
      writeFileSync(join(root, "src", `sub${i}`, "file.ts"), `export const n = ${i};\n`);
    }

    const openHandles = new Set<DirWatchHandle>();
    let totalOpened = 0;
    let tick = 0;
    let closePromise: Promise<void> | null = null;
    const batches: CandidateBatch[] = [];
    const delivered: number[] = [];
    const errors: Error[] = [];

    const backend = createDirBackend({
      clock: () => {
        // Every check exceeds STAT_CHUNK_MS (10 ms), so the start scan yields between directories.
        tick += 20;
        return tick;
      },
      watch: (dir, options, listener) => {
        const real = nodeWatch(dir, options, listener);
        const handle: DirWatchHandle = {
          close() {
            openHandles.delete(handle);
            real.close();
          },
          on(event, fn) {
            return real.on(event, fn);
          },
        };
        openHandles.add(handle);
        totalOpened += 1;
        if (totalOpened === 3 && feed !== null && closePromise === null) {
          // Stop mid-scan while watches are open and subdirectories are still queued.
          writeFileSync(join(root, "src/a.ts"), "edited while stopping\n");
          closePromise = feed.close();
        }
        return handle;
      },
    });

    feed = createChangeFeed({
      root,
      backend,
      onBatch: (batch) => {
        batches.push(batch);
      },
      onDelivered: (startedAt) => {
        delivered.push(startedAt);
      },
      onError: (error) => {
        errors.push(error);
      },
      timings: { reconcileIntervalMs: 60_000 },
    });

    const startPromise = feed.start();
    await waitFor(() => closePromise !== null);
    await Promise.all([startPromise, closePromise]);
    await delay(150);

    expect(totalOpened).toBeGreaterThanOrEqual(3);
    expect(totalOpened).toBeLessThan(15);
    expect(openHandles.size).toBe(0);
    expect(batches).toEqual([]);
    expect(delivered).toEqual([]);
    expect(errors).toEqual([]);
  });

  it("aborts the backend start signal, waits for watch to settle, and closes a subscription returned after close", async () => {
    const captured: {
      signal: AbortSignal | undefined;
      listener: WatchListener | undefined;
      resolve: ((sub: WatchSubscription) => void) | undefined;
    } = { signal: undefined, listener: undefined, resolve: undefined };
    let subClosed = false;
    const batches: CandidateBatch[] = [];
    const errors: Error[] = [];

    const backend: WatcherBackend = {
      name: "chokidar",
      watch(
        _spec: WatchSpec,
        listener: WatchListener,
        options?: WatchOptions,
      ): Promise<WatchSubscription> {
        captured.signal = options?.signal;
        captured.listener = listener;
        return new Promise<WatchSubscription>((resolve) => {
          captured.resolve = resolve;
        });
      },
    };

    feed = createChangeFeed({
      root,
      backend,
      onBatch: (batch) => {
        batches.push(batch);
      },
      onError: (error) => {
        errors.push(error);
      },
      timings: { reconcileIntervalMs: 60_000 },
    });

    const startPromise = feed.start();
    await waitFor(() => captured.resolve !== undefined);
    expect(captured.signal).toBeDefined();
    expect(captured.signal?.aborted).toBe(false);

    let closeSettled = false;
    const closePromise = feed.close().then(() => {
      closeSettled = true;
    });
    expect(captured.signal?.aborted).toBe(true);

    // Feed.close must wait until the backend's in-flight watch resolves and closes its subscription.
    await delay(50);
    expect(closeSettled).toBe(false);

    captured.resolve?.({
      async update() {},
      async close() {
        subClosed = true;
      },
    });
    captured.listener?.onHints([{ path: join(root, "src/a.ts"), kind: "change" }]);

    await Promise.all([startPromise, closePromise]);
    await delay(150);

    expect(closeSettled).toBe(true);
    expect(subClosed).toBe(true);
    expect(batches).toEqual([]);
    expect(errors).toEqual([]);
  });

  it("opens no watch when closed before start or before backend.watch begins", async () => {
    let watchCalls = 0;
    const backend: WatcherBackend = {
      name: "dir",
      async watch() {
        watchCalls += 1;
        return { async update() {}, async close() {} };
      },
    };
    const batches: CandidateBatch[] = [];
    const errors: Error[] = [];

    // Closed before start.
    feed = createChangeFeed({
      root,
      backend,
      onBatch: (batch) => {
        batches.push(batch);
      },
      onError: (error) => {
        errors.push(error);
      },
      timings: { reconcileIntervalMs: 60_000 },
    });
    await feed.close();
    await feed.start();
    expect(watchCalls).toBe(0);

    // Closed immediately after start begins (while realpath / gitStatus is still running).
    feed = createChangeFeed({
      root,
      backend,
      onBatch: (batch) => {
        batches.push(batch);
      },
      onError: (error) => {
        errors.push(error);
      },
      timings: { reconcileIntervalMs: 60_000 },
    });
    const starting = feed.start();
    const closing = feed.close();
    await Promise.all([starting, closing]);

    expect(watchCalls).toBe(0);
    expect(batches).toEqual([]);
    expect(errors).toEqual([]);
  });
});
