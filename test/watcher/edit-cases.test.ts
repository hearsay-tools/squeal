import {
  appendFileSync,
  linkSync,
  mkdirSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { BatchLog, delay, git, makeRepo, waitFor } from "./helpers.js";
import { LINUX_BACKENDS } from "./linux-backends.js";

const WATCH_TIMEOUT_MS = 5_000;

function write(dir: string, rel: string, content = "x\n"): void {
  const abs = join(dir, rel);
  mkdirSync(dirname(abs), { recursive: true });
  writeFileSync(abs, content);
}

function commitAll(root: string, message: string): void {
  git(root, "add", ".");
  git(root, "commit", "-q", "-m", message);
}

/**
 * Row 025-36: pins every edit case of `docs/specifications/025-performance/research/watch-count.md`
 * section 3 (`cases.sh`) through a real `ChangeFeed` whose reconciliation interval is 600 s so
 * only watch batches (`trigger: "watch"`) can deliver each path within 5 s.
 */
describe.runIf(process.platform === "linux").each(LINUX_BACKENDS)(
  "$name edit cases",
  { timeout: 30_000 },
  ({ make }) => {
    let root: string;
    let cleanup: () => void;
    let log: BatchLog;
    let tracked: Set<string>;
    let errors: Error[];
    let feed: ChangeFeed | null;

    const startFeed = async () => {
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
    };

    const waitWatchPaths = (paths: readonly string[]) =>
      waitFor(() => paths.every((p) => log.hasWatch(p)), WATCH_TIMEOUT_MS);

    const waitWatchSizes = (sizes: Readonly<Record<string, number>>) =>
      waitFor(
        () =>
          Object.entries(sizes).every(
            ([path, size]) => log.findWatch(path)?.candidate.stat?.size === size,
          ),
        WATCH_TIMEOUT_MS,
      );

    beforeEach(() => {
      ({ root, cleanup } = makeRepo());
      log = new BatchLog();
      tracked = new Set();
      errors = [];
      feed = null;
    });

    afterEach(async () => {
      await feed?.close();
      cleanup();
      expect(errors).toEqual([]);
    });

    it("delivers an in-place write", async () => {
      await startFeed();
      const content = "in-place edit\n";
      writeFileSync(join(root, "src/a.ts"), content);

      await waitWatchSizes({ "src/a.ts": content.length });
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers an atomic save and a write after it", async () => {
      await startFeed();
      const saved = "atomic save\n";
      writeFileSync(join(root, "src/.a.ts.tmp.4242"), saved);
      renameSync(join(root, "src/.a.ts.tmp.4242"), join(root, "src/a.ts"));

      await waitWatchSizes({ "src/a.ts": saved.length });

      await delay(200);
      log.clear();
      const after = "written after the atomic save\n";
      writeFileSync(join(root, "src/a.ts"), after);

      await waitWatchSizes({ "src/a.ts": after.length });
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers rename of a file", async () => {
      await startFeed();
      renameSync(join(root, "src/a.ts"), join(root, "src/a-renamed.ts"));

      await waitWatchPaths(["src/a.ts", "src/a-renamed.ts"]);
      expect(log.findWatch("src/a.ts")?.candidate.stat).toBeNull();
      expect(log.findWatch("src/a-renamed.ts")?.candidate.stat).not.toBeNull();
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers delete of a file", async () => {
      await startFeed();
      rmSync(join(root, "src/a.ts"));

      await waitWatchPaths(["src/a.ts"]);
      expect(log.findWatch("src/a.ts")?.candidate.stat).toBeNull();
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers rename of a directory", async () => {
      write(root, "src/rd/a.ts", "a\n");
      write(root, "src/rd/b.ts", "b\n");
      write(root, "src/rd/sub/c.ts", "c\n");
      commitAll(root, "add rd");
      await startFeed();

      renameSync(join(root, "src/rd"), join(root, "src/rd-moved"));

      const oldPaths = ["src/rd/a.ts", "src/rd/b.ts", "src/rd/sub/c.ts"];
      const newPaths = ["src/rd-moved/a.ts", "src/rd-moved/b.ts", "src/rd-moved/sub/c.ts"];
      await waitWatchPaths([...oldPaths, ...newPaths]);
      for (const p of oldPaths) expect(log.findWatch(p)?.candidate.stat).toBeNull();
      for (const p of newPaths) expect(log.findWatch(p)?.candidate.stat).not.toBeNull();
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers delete of a directory", async () => {
      write(root, "src/dd/a.ts", "a\n");
      write(root, "src/dd/b.ts", "b\n");
      write(root, "src/dd/sub/c.ts", "c\n");
      commitAll(root, "add dd");
      await startFeed();

      rmSync(join(root, "src/dd"), { recursive: true, force: true });

      const oldPaths = ["src/dd/a.ts", "src/dd/b.ts", "src/dd/sub/c.ts"];
      await waitWatchPaths(oldPaths);
      for (const p of oldPaths) expect(log.findWatch(p)?.candidate.stat).toBeNull();
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a write inside a renamed directory that has subdirectories", async () => {
      write(root, "src/rd/top.ts", "top\n");
      write(root, "src/rd/sub/nested.ts", "nested\n");
      write(root, "src/rd/sub/deep/leaf.ts", "leaf\n");
      commitAll(root, "add nested rd");
      await startFeed();

      renameSync(join(root, "src/rd"), join(root, "src/rd-moved"));
      await waitWatchPaths([
        "src/rd-moved/top.ts",
        "src/rd-moved/sub/nested.ts",
        "src/rd-moved/sub/deep/leaf.ts",
      ]);

      await delay(200);
      log.clear();
      appendFileSync(join(root, "src/rd-moved/top.ts"), "edited\n");
      appendFileSync(join(root, "src/rd-moved/sub/nested.ts"), "edited\n");
      appendFileSync(join(root, "src/rd-moved/sub/deep/leaf.ts"), "edited\n");
      write(root, "src/rd-moved/sub/deep/added.ts", "added\n");

      await waitWatchSizes({
        "src/rd-moved/top.ts": "top\nedited\n".length,
        "src/rd-moved/sub/nested.ts": "nested\nedited\n".length,
        "src/rd-moved/sub/deep/leaf.ts": "leaf\nedited\n".length,
        "src/rd-moved/sub/deep/added.ts": "added\n".length,
      });
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a new directory with three levels written at once", async () => {
      await startFeed();
      mkdirSync(join(root, "src/nd/a/b"), { recursive: true });
      writeFileSync(join(root, "src/nd/f.ts"), "1\n");
      writeFileSync(join(root, "src/nd/a/f.ts"), "2\n");
      writeFileSync(join(root, "src/nd/a/b/f.ts"), "3\n");

      await waitWatchPaths(["src/nd/f.ts", "src/nd/a/f.ts", "src/nd/a/b/f.ts"]);
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a later write in a directory made inside a new directory", async () => {
      await startFeed();
      mkdirSync(join(root, "src/late/a/b"), { recursive: true });
      await delay(400);
      log.clear();

      const late = "late write\n";
      writeFileSync(join(root, "src/late/a/b/f.ts"), late);
      await waitWatchSizes({ "src/late/a/b/f.ts": late.length });
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a checkout of 100 files", async () => {
      git(root, "checkout", "-q", "-b", "co");
      const files: string[] = [];
      for (let i = 1; i <= 100; i++) {
        const rel = `src/co/c${String(i).padStart(3, "0")}.ts`;
        write(root, rel, `export const n = ${i};\n`);
        files.push(rel);
      }
      commitAll(root, "add 100 files");
      git(root, "checkout", "-q", "main");
      await startFeed();

      git(root, "checkout", "-q", "co");
      await waitWatchPaths(files);
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a write behind a symlinked directory and a new file there", async () => {
      write(root, "src/real/item.ts", "initial\n");
      symlinkSync("real", join(root, "src/alias"));
      commitAll(root, "add symlinked directory");
      await startFeed();

      appendFileSync(join(root, "src/alias/item.ts"), "edited\n");
      writeFileSync(join(root, "src/alias/added.ts"), "added\n");

      await waitWatchSizes({
        "src/real/item.ts": "initial\nedited\n".length,
        "src/alias/item.ts": "initial\nedited\n".length,
        "src/real/added.ts": "added\n".length,
        "src/alias/added.ts": "added\n".length,
      });
      expect(feed?.passesStarted).toBe(1);
    });

    it("delivers a write and a new file behind a linked directory outside the root", async () => {
      const outside = join(root, "../outside");
      write(outside, "base.ts", "initial\n");
      symlinkSync("../outside", join(root, "ext"));
      commitAll(root, "add linked directory");
      await startFeed();

      appendFileSync(join(outside, "base.ts"), "edited\n");
      writeFileSync(join(outside, "added.ts"), "added\n");

      await waitWatchSizes({
        "ext/base.ts": "initial\nedited\n".length,
        "ext/added.ts": "added\n".length,
      });
      expect(feed?.passesStarted).toBe(1);
    });

    it("ignores a nested repository that appears and files written in it", async () => {
      await startFeed();

      const nested = join(root, "src/nest");
      mkdirSync(nested);
      git(nested, "init", "-q", "-b", "main");
      writeFileSync(join(nested, "a.ts"), "a\n");
      await delay(200);
      appendFileSync(join(nested, "a.ts"), "b\n");
      writeFileSync(join(nested, "b.ts"), "b\n");

      // Sentinel write confirms the watcher is still delivering events after the nested repo writes.
      writeFileSync(join(root, "src/a.ts"), "sentinel\n");
      await waitWatchPaths(["src/a.ts"]);
      await delay(300);

      const nestedPaths = log.paths().filter((p) => p === "src/nest" || p.startsWith("src/nest/"));
      expect(nestedPaths).toEqual([]);
    });

    it("delivers a write through a hard link outside the tree", async () => {
      const outside = join(root, "../hardlink-a.ts");
      linkSync(join(root, "src/a.ts"), outside);
      await startFeed();

      const content = "edited through hard link\n";
      writeFileSync(outside, content);

      await waitWatchSizes({ "src/a.ts": content.length });
      expect(feed?.passesStarted).toBe(1);
    });
  },
);
