import {
  appendFileSync,
  linkSync,
  mkdirSync,
  watch as nodeWatch,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { WatchHint } from "../../src/core/types/watcher.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { createDirBackend, type DirWatchHandle } from "../../src/core/watcher/dir-backend.js";
import { BatchLog, delay, makeRepo, waitFor } from "./helpers.js";
import { LINUX_BACKENDS } from "./linux-backends.js";

const WATCH_TIMEOUT_MS = 5_000;

describe.runIf(process.platform === "linux")(
  "hard-linked files under a linked directory (review B1)",
  { timeout: 30_000 },
  () => {
    let root: AbsolutePath;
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

    it.each(LINUX_BACKENDS)(
      "excludes a hard-linked file below a linked target's .gitignore with no hint after exclusion ($name)",
      async ({ make }) => {
        const target = join(root, "../target");
        mkdirSync(join(target, "gen"), { recursive: true });
        mkdirSync(join(target, "keep"), { recursive: true });
        const targetFile = join(target, "gen/a.ts");
        const keepFile = join(target, "keep/ok.ts");
        const outside = join(root, "../outside-a.ts");
        writeFileSync(targetFile, "v1\n");
        writeFileSync(keepFile, "ok1\n");
        linkSync(targetFile, outside);
        symlinkSync(target, join(root, "lib"));

        const log = new BatchLog();
        const tracked = new Set<string>(["lib"]);
        const errors: Error[] = [];
        feed = createChangeFeed({
          root,
          backend: make(),
          onBatch: (batch) => {
            log.push(batch);
            for (const entry of batch.paths) {
              if (entry.stat === null) tracked.delete(entry.path);
              else tracked.add(entry.path);
            }
          },
          onError: (error) => errors.push(error),
          trackedPaths: () => tracked,
          timings: { reconcileIntervalMs: 600_000 },
        });
        await feed.start();
        log.clear();

        // Before exclusion, writing through the outside hard link reaches a watch batch.
        const beforeExclusion = "v2-before-exclusion\n";
        writeFileSync(outside, beforeExclusion);
        await waitFor(
          () => log.findWatch("lib/gen/a.ts")?.candidate.stat?.size === beforeExclusion.length,
          WATCH_TIMEOUT_MS,
        );

        // Exclude `gen/` via the target's `.gitignore` and wait for the exclusion update to settle.
        writeFileSync(join(target, ".gitignore"), "gen/\n");
        await delay(400);
        log.clear();

        // Append through the outside hard link, then touch a watched file in the target to flush.
        appendFileSync(outside, "v3-after-exclusion\n");
        const keepEdited = "ok2-flush\n";
        writeFileSync(keepFile, keepEdited);
        await waitFor(
          () => log.findWatch("lib/keep/ok.ts")?.candidate.stat?.size === keepEdited.length,
          WATCH_TIMEOUT_MS,
        );
        await delay(200);

        expect(log.findWatch("lib/gen/a.ts")).toBeUndefined();
        expect(errors).toEqual([]);
      },
    );

    it("closes the hard-link file watch handle on linked target exclusion, does not re-arm on the next pass, and restores it when included again", async () => {
      const target = join(root, "../target");
      mkdirSync(join(target, "gen"), { recursive: true });
      mkdirSync(join(target, "keep"), { recursive: true });
      const targetGen = join(target, "gen");
      const targetFile = join(targetGen, "a.ts");
      const keepFile = join(target, "keep/ok.ts");
      const outside = join(root, "../outside-a.ts");
      writeFileSync(targetFile, "v1\n");
      writeFileSync(keepFile, "ok1\n");
      linkSync(targetFile, outside);
      symlinkSync(target, join(root, "lib"));

      const active = new Map<AbsolutePath, Set<DirWatchHandle>>();
      const addActive = (path: AbsolutePath, handle: DirWatchHandle): void => {
        let set = active.get(path);
        if (set === undefined) {
          set = new Set();
          active.set(path, set);
        }
        set.add(handle);
      };
      const removeActive = (path: AbsolutePath, handle: DirWatchHandle): void => {
        const set = active.get(path);
        if (set === undefined) return;
        set.delete(handle);
        if (set.size === 0) active.delete(path);
      };
      const activeUnderExcluded = (): AbsolutePath[] =>
        [...active.keys()].filter(
          (p) =>
            p === targetGen ||
            p.startsWith(`${targetGen}/`) ||
            p === join(root, "lib/gen") ||
            p.startsWith(`${join(root, "lib/gen")}/`),
        );

      const innerBackend = createDirBackend({
        watch: (path, options, listener) => {
          const real = nodeWatch(path, options, listener);
          const handle: DirWatchHandle = {
            close: () => {
              removeActive(path, handle);
              real.close();
            },
            on: (event, cb) => real.on(event, cb),
          };
          addActive(path, handle);
          return handle;
        },
      });

      const observedHints: WatchHint[] = [];
      const backend = {
        name: innerBackend.name,
        watch: (
          spec: Parameters<typeof innerBackend.watch>[0],
          listener: Parameters<typeof innerBackend.watch>[1],
          options?: Parameters<typeof innerBackend.watch>[2],
        ) =>
          innerBackend.watch(
            spec,
            {
              onHints: (hints) => {
                observedHints.push(...hints);
                listener.onHints(hints);
              },
              onDropped: (reason) => listener.onDropped(reason),
              onError: (error) => listener.onError(error),
            },
            options,
          ),
      };

      const log = new BatchLog();
      const tracked = new Set<string>(["lib"]);
      const errors: Error[] = [];
      feed = createChangeFeed({
        root,
        backend,
        onBatch: (batch) => {
          log.push(batch);
          for (const entry of batch.paths) {
            if (entry.stat === null) tracked.delete(entry.path);
            else tracked.add(entry.path);
          }
        },
        onError: (error) => errors.push(error),
        trackedPaths: () => tracked,
        timings: { reconcileIntervalMs: 600_000 },
      });
      await feed.start();

      // The hard-link file watch is owned by the linked target's subscription, not the root's.
      expect(active.has(targetFile)).toBe(true);
      expect(active.has(join(root, "lib/gen/a.ts"))).toBe(false);

      // Write target `.gitignore` to exclude `gen/` and wait for all handles under `gen/` to close.
      writeFileSync(join(target, ".gitignore"), "gen/\n");
      await waitFor(() => activeUnderExcluded().length === 0, WATCH_TIMEOUT_MS);

      observedHints.length = 0;
      log.clear();
      appendFileSync(outside, "v2-excluded\n");
      const keepEdited = "ok2-flush\n";
      writeFileSync(keepFile, keepEdited);
      await waitFor(
        () => log.findWatch("lib/keep/ok.ts")?.candidate.stat?.size === keepEdited.length,
        WATCH_TIMEOUT_MS,
      );
      await delay(150);

      expect(
        observedHints.filter((h) => h.path === targetFile || h.path === join(root, "lib/gen/a.ts")),
      ).toEqual([]);
      expect(log.findWatch("lib/gen/a.ts")).toBeUndefined();

      // Explicit full reconciliation pass must not re-arm the excluded file watch.
      await feed.reconcile("interval");
      expect(activeUnderExcluded()).toEqual([]);

      // Removing the exclusion re-watches `gen/` in place; the next pass re-arms the hard-link file watch.
      rmSync(join(target, ".gitignore"));
      await waitFor(() => active.has(targetGen), WATCH_TIMEOUT_MS);
      await feed.reconcile("interval");
      expect(active.has(targetFile)).toBe(true);

      log.clear();
      const restored = "v3-restored\n";
      writeFileSync(outside, restored);
      await waitFor(
        () => log.findWatch("lib/gen/a.ts")?.candidate.stat?.size === restored.length,
        WATCH_TIMEOUT_MS,
      );

      await feed.close();
      feed = null;
      expect(active.size).toBe(0);
      expect(errors).toEqual([]);
    });

    it("maps a linked hard-link file watch to every alias and keeps explicit extraFiles watched across target exclusions", async () => {
      const target = join(root, "../target");
      mkdirSync(join(target, "gen"), { recursive: true });
      const sharedFile = join(target, "shared.ts");
      const extraTargetFile = join(target, "gen/extra.ts");
      const outsideShared = join(root, "../outside-shared.ts");
      const outsideExtra = join(root, "../outside-extra.ts");
      writeFileSync(sharedFile, "shared-v1\n");
      writeFileSync(extraTargetFile, "extra-v1\n");
      writeFileSync(join(target, ".gitignore"), "gen/\n");
      linkSync(sharedFile, outsideShared);
      linkSync(extraTargetFile, outsideExtra);
      symlinkSync(target, join(root, "lib1"));
      symlinkSync(target, join(root, "lib2"));

      const active = new Map<AbsolutePath, number>();
      const backend = createDirBackend({
        watch: (path, options, listener) => {
          active.set(path, (active.get(path) ?? 0) + 1);
          const real = nodeWatch(path, options, listener);
          let closed = false;
          return {
            close: () => {
              if (!closed) {
                closed = true;
                const next = (active.get(path) ?? 1) - 1;
                if (next <= 0) active.delete(path);
                else active.set(path, next);
              }
              real.close();
            },
            on: (event, cb) => real.on(event, cb),
          };
        },
      });

      const log = new BatchLog();
      const tracked = new Set<string>(["lib1", "lib2"]);
      const errors: Error[] = [];
      feed = createChangeFeed({
        root,
        backend,
        extraFiles: ["lib1/gen/extra.ts"],
        onBatch: (batch) => {
          log.push(batch);
          for (const entry of batch.paths) {
            if (entry.stat === null) tracked.delete(entry.path);
            else tracked.add(entry.path);
          }
        },
        onError: (error) => errors.push(error),
        trackedPaths: () => tracked,
        timings: { reconcileIntervalMs: 600_000 },
      });
      await feed.start();
      log.clear();

      // One file watch on target/shared.ts serves both aliases `lib1` and `lib2`.
      expect(active.get(sharedFile)).toBe(1);
      const sharedEdited = "shared-v2-aliased\n";
      writeFileSync(outsideShared, sharedEdited);
      await waitFor(
        () =>
          log.findWatch("lib1/shared.ts")?.candidate.stat?.size === sharedEdited.length &&
          log.findWatch("lib2/shared.ts")?.candidate.stat?.size === sharedEdited.length,
        WATCH_TIMEOUT_MS,
      );

      // Explicit extraFile under an excluded linked dir stays watched through its outside hard link.
      log.clear();
      const extraEdited = "extra-v2-still-watched\n";
      writeFileSync(outsideExtra, extraEdited);
      await waitFor(
        () => log.findWatch("lib1/gen/extra.ts")?.candidate.stat?.size === extraEdited.length,
        WATCH_TIMEOUT_MS,
      );

      // Removing it from extraFiles releases the file watch and stops delivery.
      await feed.setExtraFiles([]);
      expect(active.has(join(root, "lib1/gen/extra.ts"))).toBe(false);
      expect(active.has(extraTargetFile)).toBe(false);

      log.clear();
      appendFileSync(outsideExtra, "extra-v3-unwatched\n");
      const sentinel = "shared-v3-flush\n";
      writeFileSync(outsideShared, sentinel);
      await waitFor(
        () => log.findWatch("lib1/shared.ts")?.candidate.stat?.size === sentinel.length,
        WATCH_TIMEOUT_MS,
      );
      await delay(150);
      expect(log.findWatch("lib1/gen/extra.ts")).toBeUndefined();
      expect(errors).toEqual([]);
    });
  },
);
