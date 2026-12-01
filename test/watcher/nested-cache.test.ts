import { mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { WatchHint, WatchSubscription } from "../../src/core/types/watcher.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import { chokidarBackend } from "../../src/core/watcher/chokidar-backend.js";
import { BatchLog, delay, git, makeRepo, waitFor } from "./helpers.js";

const existsCalls: string[] = [];
let onExistsCheck: ((path: string, exists: boolean) => void) | null = null;

vi.mock("node:fs", async (importOriginal) => {
  const actual = await importOriginal<typeof import("node:fs")>();
  return {
    ...actual,
    existsSync: (path: Parameters<typeof actual.existsSync>[0]) => {
      const result = actual.existsSync(path);
      if (typeof path === "string") {
        existsCalls.push(path);
        onExistsCheck?.(path, result);
      }
      return result;
    },
  };
});

/** Inotify watches this process holds: one `inotify wd:` line per watched inode. */
function inotifyWatches(): number {
  let count = 0;
  for (const fd of readdirSync("/proc/self/fdinfo")) {
    let info: string;
    try {
      info = readFileSync(`/proc/self/fdinfo/${fd}`, "utf8");
    } catch {
      continue;
    }
    count += info.split("\n").filter((line) => line.startsWith("inotify wd:")).length;
  }
  return count;
}

/** Directories strictly below `root`, skipping named relative paths. */
function countDirsBelow(root: string, skip: readonly string[], rel = ""): number {
  let count = 0;
  const dir = rel === "" ? root : join(root, rel);
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const child = rel === "" ? entry.name : `${rel}/${entry.name}`;
    if (skip.includes(child)) continue;
    count += 1 + countDirsBelow(root, skip, child);
  }
  return count;
}

describe("chokidarBackend nested-repo cache (row 025-35)", { timeout: 30_000 }, () => {
  let root: string;
  let cleanup: () => void;
  let sub: WatchSubscription | null;
  let feed: ChangeFeed | null;
  let hints: WatchHint[];
  let errors: Error[];

  const watchRoot = async (excluded: string[] = [join(root, ".git")]) => {
    sub = await chokidarBackend.watch(
      { root, excluded, extraFiles: [] },
      {
        onHints: (batch) => hints.push(...batch),
        onDropped: () => {},
        onError: (error) => errors.push(error),
      },
    );
    return sub;
  };

  beforeEach(() => {
    ({ root, cleanup } = makeRepo());
    sub = null;
    feed = null;
    hints = [];
    errors = [];
    existsCalls.length = 0;
    onExistsCheck = null;
  });

  afterEach(async () => {
    onExistsCheck = null;
    await sub?.close();
    await feed?.close();
    cleanup();
    expect(errors).toEqual([]);
  });

  it("a .git created under a watched directory while the answer is cached excludes what follows at once", async () => {
    const subDir = join(root, "sub");
    const subGit = join(subDir, ".git");
    mkdirSync(subDir, { recursive: true });
    writeFileSync(join(subDir, "a.ts"), "1\n");

    await watchRoot();
    expect(existsCalls).toContain(subGit);

    // Add a file inside `sub` to verify the cached `false` answer is in use.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "cached.ts"), "2\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "cached.ts")));
    expect(existsCalls.filter((p) => p === subGit)).toEqual([]);

    // Create a `.git` file (not a directory, so `addDir` does not fire).
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(subGit, "gitdir: ../elsewhere\n");
    await waitFor(() => hints.some((h) => h.path === subGit));

    // A new file written under `sub` right after `.git` must be excluded at once.
    hints.length = 0;
    writeFileSync(join(subDir, "after.ts"), "3\n");
    writeFileSync(join(root, "control.ts"), "ok\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "control.ts")));
    await delay(200);

    expect(hints.some((h) => h.path === join(subDir, "after.ts"))).toBe(false);
    expect(existsCalls).toContain(subGit);

    // Positive (`true`) answers are never cached, so subsequent checks re-read `existsSync`.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "after2.ts"), "4\n");
    writeFileSync(join(root, "control2.ts"), "ok2\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "control2.ts")));
    await delay(200);

    expect(hints.some((h) => h.path === join(subDir, "after2.ts"))).toBe(false);
    expect(existsCalls).toContain(subGit);
  });

  it("a .git removed while cached admits what follows", async () => {
    const subDir = join(root, "sub");
    const subGit = join(subDir, ".git");
    mkdirSync(subDir, { recursive: true });
    writeFileSync(subGit, "gitdir: ../elsewhere\n");
    writeFileSync(join(subDir, "inside.ts"), "1\n");

    await watchRoot();
    expect(existsCalls).toContain(subGit);

    // Positive (`true`) answers are always re-read rather than cached.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "hidden.ts"), "2\n");
    writeFileSync(join(root, "control1.ts"), "c1\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "control1.ts")));
    await delay(200);
    expect(hints.some((h) => h.path === join(subDir, "hidden.ts"))).toBe(false);
    expect(existsCalls).toContain(subGit);

    // Remove the `.git` file (triggers `unlink`, not `unlinkDir`) and wait for the hint.
    existsCalls.length = 0;
    hints.length = 0;
    rmSync(subGit);
    await waitFor(() => hints.some((h) => h.path === subGit && h.kind === "unlink"));

    // What follows in `sub` is admitted immediately, and the negative answer is then cached.
    writeFileSync(join(subDir, "admitted.ts"), "3\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "admitted.ts")));
    expect(existsCalls).toContain(subGit);

    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "admitted2.ts"), "4\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "admitted2.ts")));
    expect(existsCalls.filter((p) => p === subGit)).toEqual([]);
  });

  it("a .git removed in the same read as a new sibling leaves the sibling watched", async () => {
    const subDir = join(root, "sub");
    const subGit = join(subDir, ".git");
    const sibling = join(subDir, "sibling.ts");
    mkdirSync(subDir, { recursive: true });
    writeFileSync(subGit, "gitdir: ../elsewhere\n");
    writeFileSync(join(subDir, "inside.ts"), "1\n");

    await watchRoot();
    expect(existsCalls).toContain(subGit);

    // While `.git` is present, a true answer is always re-read (never cached).
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "still-hidden.ts"), "2\n");
    writeFileSync(join(root, "control.ts"), "ok\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "control.ts")));
    await delay(150);
    expect(hints.some((h) => h.path === join(subDir, "still-hidden.ts"))).toBe(false);
    expect(existsCalls).toContain(subGit);

    // Remove `.git` and create `sibling.ts` back-to-back in the same directory read,
    // before chokidar can emit `unlink` for `.git`.
    existsCalls.length = 0;
    hints.length = 0;
    rmSync(subGit);
    writeFileSync(sibling, "created\n");

    await waitFor(() => hints.some((h) => h.path === sibling && h.kind === "add"));
    expect(existsCalls).toContain(subGit);

    // Confirm `sibling.ts` is left watched: a later edit emits a change hint.
    await delay(50);
    hints.length = 0;
    writeFileSync(sibling, "edited-after-creation\n");
    await waitFor(() => hints.some((h) => h.path === sibling && h.kind === "change"));
  });

  it("a directory removed and created again with a .git inside is not watched below", async () => {
    const pkgDir = join(root, "pkg");
    const pkgGit = join(pkgDir, ".git");
    mkdirSync(join(pkgDir, "src"), { recursive: true });
    writeFileSync(join(pkgDir, "src/a.ts"), "1\n");

    // Stage a replacement directory with its own `.git` and many nested files.
    const staged = join(root, "../staged-pkg");
    mkdirSync(join(staged, "src"), { recursive: true });
    git(staged, "init", "-q", "-b", "main");
    for (let d = 0; d < 10; d++) {
      const dir = join(staged, `deep/d${d}`);
      mkdirSync(dir, { recursive: true });
      for (let f = 0; f < 20; f++) {
        writeFileSync(join(dir, `f${f}.ts`), `${d}-${f}\n`);
      }
    }
    writeFileSync(join(staged, "src/b.ts"), "b\n");

    await watchRoot();
    expect(existsCalls).toContain(pkgGit);

    // Add a file inside `pkg/src` to verify `pkg` is cached as `false`.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(pkgDir, "src/cached.ts"), "2\n");
    await waitFor(() => hints.some((h) => h.path === join(pkgDir, "src/cached.ts")));
    expect(existsCalls.filter((p) => p === pkgGit)).toEqual([]);

    // Remove `pkg` and wait for `unlinkDir`.
    hints.length = 0;
    rmSync(pkgDir, { recursive: true });
    await waitFor(() => hints.some((h) => h.path === pkgDir && h.kind === "unlink"));

    const watchesBefore = process.platform === "linux" ? inotifyWatches() : 0;

    // Recreate `pkg` already holding `.git` and 200+ nested files.
    hints.length = 0;
    renameSync(staged, pkgDir);
    await waitFor(() => hints.some((h) => h.path === pkgGit));

    writeFileSync(join(pkgDir, "src/after.ts"), "after\n");
    writeFileSync(join(root, "control.ts"), "ok\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "control.ts")));
    await delay(200);

    const insidePkg = hints.filter(
      (h) => h.path.startsWith(`${pkgDir}/`) && basename(h.path) !== ".git",
    );
    expect(insidePkg).toEqual([]);
    if (process.platform === "linux") {
      // Only `pkg` and `pkg/.git` (not the 10 subdirs and 200 files beneath `pkg`).
      expect(inotifyWatches() - watchesBefore).toBeLessThanOrEqual(10);
    }
  });

  it("a .git created during chokidar's initial scan ends with the same feed candidates as today", async () => {
    const subDir = join(root, "sub");
    const subGit = join(subDir, ".git");
    mkdirSync(join(subDir, "deep"), { recursive: true });
    writeFileSync(join(subDir, "a.ts"), "a\n");
    writeFileSync(join(subDir, "b.ts"), "b\n");
    writeFileSync(join(subDir, "deep/c.ts"), "c\n");

    let createdDuringScan = false;
    onExistsCheck = (path, exists) => {
      if (!createdDuringScan && path === subGit && !exists) {
        createdDuringScan = true;
        // Create a real nested repository right after `sub -> false` is read during initial scan.
        git(subDir, "init", "-q", "-b", "main");
      }
    };

    const log = new BatchLog();
    feed = createChangeFeed({
      root,
      backend: chokidarBackend,
      onBatch: log.push,
      onError: (error) => errors.push(error),
      trackedPaths: () => ["README.md", "src/a.ts", "src/lib/b.ts"],
      timings: { reconcileIntervalMs: 60_000 },
    });
    await feed.start();

    expect(createdDuringScan).toBe(true);
    expect(log.batches[0]?.trigger).toBe("interval");
    expect(log.batches[0]?.paths.map((p) => p.path)).toEqual([
      ".gitignore",
      "README.md",
      "src/a.ts",
      "src/lib/b.ts",
    ]);

    // After start, edits inside `sub` produce no candidates while outer edits still arrive.
    const from = log.batches.length;
    writeFileSync(join(subDir, "a.ts"), "edited inside nested\n");
    writeFileSync(join(subDir, "after.ts"), "new inside nested\n");
    writeFileSync(join(root, "src/a.ts"), "edited outside\n");
    await waitFor(() =>
      log.batches
        .slice(from)
        .some((b) => b.trigger === "watch" && b.paths.some((p) => p.path === "src/a.ts")),
    );
    await delay(200);
    await feed.reconcile("interval");

    const subPaths = log.paths().filter((p) => p === "sub" || p.startsWith("sub/"));
    expect(subPaths).toEqual([]);
    expect(feed.spec?.excluded).toContain(subDir);
  });

  it("one rescan calls existsSync at most once per directory", async () => {
    for (const branch of ["a", "b", "c", "d"]) {
      for (const depth of ["l1", "l1/l2", "l1/l2/l3"]) {
        const dir = join(root, "tree", branch, depth);
        mkdirSync(dir, { recursive: true });
        for (let i = 0; i < 5; i++) {
          writeFileSync(join(dir, `f${i}.ts`), `${branch}-${depth}-${i}\n`);
        }
      }
    }
    const ignoredDir = join(root, "ignored-later");
    mkdirSync(ignoredDir, { recursive: true });

    const subscription = await watchRoot();
    const dirCount = countDirsBelow(root, [".git", "ignored-later"]);
    expect(dirCount).toBeGreaterThanOrEqual(15);

    // Trigger one full rescan by adding a newly excluded directory.
    existsCalls.length = 0;
    await subscription.update({
      root,
      excluded: [join(root, ".git"), ignoredDir],
      extraFiles: [],
    });

    const underRoot = existsCalls.filter((p) => p.startsWith(`${root}/`));
    expect(underRoot.length).toBe(dirCount);
    expect(underRoot.length).toBeLessThanOrEqual(dirCount);
    expect(new Set(underRoot).size).toBe(underRoot.length);
  });

  it("a .git and sibling created together under a cached directory still yield no feed candidates", async () => {
    const subDir = join(root, "sub");
    mkdirSync(subDir, { recursive: true });
    writeFileSync(join(subDir, "a.ts"), "1\n");

    const fromInsideAfterGit: string[] = [];
    const log = new BatchLog();
    feed = createChangeFeed({
      root,
      backend: chokidarBackend,
      onBatch: (batch) => {
        if (readdirSync(subDir).includes(".git")) {
          fromInsideAfterGit.push(
            ...batch.paths.map((p) => p.path).filter((p) => p === "sub" || p.startsWith("sub/")),
          );
        }
        log.push(batch);
      },
      onError: (error) => errors.push(error),
      trackedPaths: () => ["README.md", "src/a.ts", "src/lib/b.ts"],
      timings: { reconcileIntervalMs: 60_000 },
    });
    await feed.start();
    expect(existsCalls).toContain(join(subDir, ".git"));

    // Create `.git` and a sibling back-to-back without waiting for chokidar's `.git` event.
    const from = log.batches.length;
    git(subDir, "init", "-q", "-b", "main");
    writeFileSync(join(subDir, "sibling.ts"), "inside\n");
    writeFileSync(join(root, "src/a.ts"), "outside\n");

    await waitFor(() => feed?.spec?.excluded.includes(subDir) === true);
    await waitFor(() =>
      log.batches
        .slice(from)
        .some((b) => b.trigger === "watch" && b.paths.some((p) => p.path === "src/a.ts")),
    );
    await delay(200);
    await feed.reconcile("interval");

    expect(fromInsideAfterGit).toEqual([]);
  });

  it("clears the cache on Filter.set and on a reported path under .git", async () => {
    const subDir = join(root, "sub");
    const subGit = join(subDir, ".git");
    const gitMarker = join(root, ".git/description");
    const ignored = join(root, "out");
    mkdirSync(subDir, { recursive: true });
    mkdirSync(ignored, { recursive: true });
    writeFileSync(join(subDir, "a.ts"), "1\n");
    writeFileSync(gitMarker, "before\n");

    const subscription = await chokidarBackend.watch(
      { root, excluded: [ignored], extraFiles: [] },
      {
        onHints: (batch) => hints.push(...batch),
        onDropped: () => {},
        onError: (error) => errors.push(error),
      },
    );
    sub = subscription;
    expect(existsCalls).toContain(subGit);

    // Non-rescan update (no newly excluded directory) runs Filter.set and empties the cache.
    existsCalls.length = 0;
    hints.length = 0;
    await subscription.update({
      root,
      excluded: [],
      extraFiles: [],
    });
    writeFileSync(join(subDir, "b.ts"), "2\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "b.ts")));
    expect(existsCalls).toContain(subGit);

    // Now `sub -> false` is cached again; confirm cache hit before testing `.git/` clear.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "b2.ts"), "2b\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "b2.ts")));
    expect(existsCalls.filter((p) => p === subGit)).toEqual([]);

    // A reported path under `.git/` clears the cache.
    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(gitMarker, "after-change\n");
    await waitFor(() => hints.some((h) => h.path === gitMarker));

    existsCalls.length = 0;
    hints.length = 0;
    writeFileSync(join(subDir, "c.ts"), "3\n");
    await waitFor(() => hints.some((h) => h.path === join(subDir, "c.ts")));
    expect(existsCalls).toContain(subGit);
  });
});
