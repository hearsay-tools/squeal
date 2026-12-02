import {
  type Dirent,
  linkSync,
  mkdirSync,
  mkdtempSync,
  lstatSync as nodeLstatSync,
  readdirSync as nodeReaddirSync,
  watch as nodeWatch,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  type Stats,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type {
  WatchHint,
  WatchListener,
  WatchSpec,
  WatchSubscription,
} from "../../src/core/types/watcher.js";
import { candidatesForReconcile } from "../../src/core/watcher/candidates.js";
import { type ChangeFeed, createChangeFeed } from "../../src/core/watcher/change-feed.js";
import {
  createDirBackend,
  type DirWatchHandle,
  dirBackend,
} from "../../src/core/watcher/dir-backend.js";
import { Exclusions } from "../../src/core/watcher/exclusions.js";
import { BatchLog, delay, git, makeRepo, waitFor } from "./helpers.js";

const WATCH_TIMEOUT_MS = 5_000;

/** Inotify watches this process holds: one `inotify wd:` line per watched inode. */
function inotifyWatches(): number {
  let count = 0;
  for (const fd of nodeReaddirSync("/proc/self/fdinfo")) {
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

function makeTempTree(): { root: AbsolutePath; cleanup: () => void } {
  const parent = realpathSync(mkdtempSync(join(tmpdir(), "squeal-hard-links-")));
  const root = join(parent, "root");
  mkdirSync(root, { recursive: true });
  return { root, cleanup: () => rmSync(parent, { recursive: true, force: true }) };
}

function makeListener(): {
  listener: WatchListener;
  hints: WatchHint[];
  errors: Error[];
  dropped: string[];
} {
  const hints: WatchHint[] = [];
  const errors: Error[] = [];
  const dropped: string[] = [];
  return {
    hints,
    errors,
    dropped,
    listener: {
      onHints: (batch) => hints.push(...batch),
      onError: (error) => errors.push(error),
      onDropped: (reason) => dropped.push(reason),
    },
  };
}

function fakeStats(kind: "file" | "dir" | "symlink", ino: number, nlink = 1): Stats {
  return {
    ino,
    nlink,
    size: 10,
    mtimeMs: 1000,
    ctimeMs: 1000,
    isDirectory: () => kind === "dir",
    isFile: () => kind === "file",
    isSymbolicLink: () => kind === "symlink",
  } as unknown as Stats;
}

function fakeDirent(name: string, kind: "file" | "dir"): Dirent {
  return {
    name,
    isDirectory: () => kind === "dir",
    isFile: () => kind === "file",
    isSymbolicLink: () => false,
  } as unknown as Dirent;
}

function limitError(code: "ENOSPC" | "EMFILE"): Error {
  return Object.assign(new Error(`${code}: System limit for number of file watchers reached`), {
    code,
    syscall: "watch",
  });
}

describe("hard-linked files (unit & injected seams)", () => {
  let root: AbsolutePath;
  let cleanup: () => void;
  let sub: WatchSubscription | null;

  beforeEach(() => {
    ({ root, cleanup } = makeTempTree());
    sub = null;
  });

  afterEach(async () => {
    await sub?.close();
    cleanup();
  });

  it("a file gaining or losing its second link while its watch is being added", async () => {
    const file = join(root, "a.ts");
    const events: string[] = [];
    const openFiles = new Set<DirWatchHandle>();
    const fileCallbacks = new Map<DirWatchHandle, (event: string, name: string | null) => void>();

    let statForFile: Stats | undefined = fakeStats("file", 42, 2);
    let onArm: (() => void) | null = null;

    const backend = createDirBackend({
      watch: (path, _opts, cb) => {
        const handle: DirWatchHandle = {
          close: () => {
            if (path === file && openFiles.delete(handle)) events.push("close");
          },
          on: () => handle,
        };
        if (path === file) {
          events.push("watch");
          openFiles.add(handle);
          fileCallbacks.set(handle, cb);
          onArm?.();
        }
        return handle;
      },
      lstatSync: (path) => {
        if (path === root) return fakeStats("dir", 1, 2);
        if (path === file) {
          events.push("lstat");
          return statForFile;
        }
        return undefined;
      },
      readdirSync: (path) => (path === root ? [fakeDirent("a.ts", "file")] : []),
    });

    const { listener, hints, errors } = makeListener();
    const spec: WatchSpec = { root, excluded: [], extraFiles: [] };
    sub = await backend.watch(spec, listener);

    // Case 1: loses its second link between arm (watch) and check (lstat).
    events.length = 0;
    statForFile = fakeStats("file", 42, 2);
    onArm = () => {
      statForFile = fakeStats("file", 42, 1);
    };
    sub.watchFiles?.(new Map([[file, 42]]));
    expect(events).toEqual(["watch", "lstat", "close"]);
    expect(openFiles.size).toBe(0);

    // Case 2: replaced by another inode between arm and check (even if new inode has nlink > 1).
    events.length = 0;
    statForFile = fakeStats("file", 42, 2);
    onArm = () => {
      statForFile = fakeStats("file", 99, 2);
    };
    sub.watchFiles?.(new Map([[file, 42]]));
    expect(events).toEqual(["watch", "lstat", "close"]);
    expect(openFiles.size).toBe(0);

    // Case 3: gains its second link between arm and check (same inode reaches nlink === 2).
    events.length = 0;
    statForFile = fakeStats("file", 42, 1);
    onArm = () => {
      statForFile = fakeStats("file", 42, 2);
    };
    sub.watchFiles?.(new Map([[file, 42]]));
    expect(events).toEqual(["watch", "lstat"]);
    expect(openFiles.size).toBe(1);

    const active = [...openFiles][0] as DirWatchHandle;
    fileCallbacks.get(active)?.("change", null);
    expect(hints).toEqual([{ path: file, kind: "change" }]);
    expect(errors).toEqual([]);
  });

  it("a file watch that fails with another error is reported once and tried again only for another inode", async () => {
    const file = join(root, "a.ts") as AbsolutePath;
    let attempts = 0;
    let ino = 7;
    const backend = createDirBackend({
      watch: (path, _options, _listener) => {
        if (path === file) {
          attempts += 1;
          throw Object.assign(new Error("EACCES: permission denied, watch"), { code: "EACCES" });
        }
        return { close: () => {}, on: () => undefined };
      },
      lstatSync: (path) => (path === file ? fakeStats("file", ino, 2) : fakeStats("dir", 1)),
      readdirSync: () => [],
    });
    const { listener, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);
    sub.watchFiles?.(new Map([[file, ino]]));
    sub.watchFiles?.(new Map([[file, ino]]));
    expect(attempts).toBe(1);
    expect(errors.map((e) => (e as NodeJS.ErrnoException).code)).toEqual(["EACCES"]);
    ino = 8;
    sub.watchFiles?.(new Map([[file, ino]]));
    expect(attempts).toBe(2);
    sub.watchFiles?.(new Map());
    sub.watchFiles?.(new Map([[file, ino]]));
    expect(attempts).toBe(3);
  });

  it("re-checks a file watch with the directory event's single lstat (no second read)", async () => {
    const file = join(root, "a.ts");
    const dirCallbacks = new Map<AbsolutePath, (event: string, name: string | null) => void>();
    const openFiles = new Set<DirWatchHandle>();
    let lstatCallsForFile = 0;
    let statForFile: Stats | undefined = fakeStats("file", 100, 2);

    const backend = createDirBackend({
      watch: (path, _opts, cb) => {
        const handle: DirWatchHandle = {
          close: () => {
            openFiles.delete(handle);
          },
          on: () => handle,
        };
        if (path === root) dirCallbacks.set(path, cb);
        else if (path === file) openFiles.add(handle);
        return handle;
      },
      lstatSync: (path) => {
        if (path === root) return fakeStats("dir", 1, 2);
        if (path === file) {
          lstatCallsForFile += 1;
          return statForFile;
        }
        return undefined;
      },
      readdirSync: (path) => (path === root ? [fakeDirent("a.ts", "file")] : []),
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);
    const fireDir = (event: string, name: string | null) => dirCallbacks.get(root)?.(event, name);
    sub.watchFiles?.(new Map([[file, 100]]));
    expect(openFiles.size).toBe(1);

    // Same inode, still hard-linked: 1 lstat, watch kept.
    lstatCallsForFile = 0;
    fireDir("change", "a.ts");
    expect(lstatCallsForFile).toBe(1);
    expect(openFiles.size).toBe(1);
    expect(hints.at(-1)).toEqual({ path: file, kind: "change" });

    // Count dropped to 1: 1 lstat, watch closed.
    lstatCallsForFile = 0;
    statForFile = fakeStats("file", 100, 1);
    fireDir("change", "a.ts");
    expect(lstatCallsForFile).toBe(1);
    expect(openFiles.size).toBe(0);

    // Re-arm on inode 100, then atomic replace with single-link inode 200: 1 lstat, watch closed.
    statForFile = fakeStats("file", 100, 2);
    sub.watchFiles?.(new Map([[file, 100]]));
    expect(openFiles.size).toBe(1);
    lstatCallsForFile = 0;
    statForFile = fakeStats("file", 200, 1);
    fireDir("rename", "a.ts");
    expect(lstatCallsForFile).toBe(1);
    expect(openFiles.size).toBe(0);

    // Re-arm on inode 100, then unlink: 1 lstat, watch closed.
    statForFile = fakeStats("file", 100, 2);
    sub.watchFiles?.(new Map([[file, 100]]));
    expect(openFiles.size).toBe(1);
    lstatCallsForFile = 0;
    statForFile = undefined;
    fireDir("rename", "a.ts");
    expect(lstatCallsForFile).toBe(1);
    expect(openFiles.size).toBe(0);
    expect(hints.at(-1)).toEqual({ path: file, kind: "unlink" });

    // Re-arm on inode 100, then replace with another hard-linked inode 300:
    // 1 lstat from the directory event + 1 verifying lstat after re-arming.
    statForFile = fakeStats("file", 100, 2);
    fireDir("rename", "a.ts");
    sub.watchFiles?.(new Map([[file, 100]]));
    const firstHandle = [...openFiles][0];
    expect(openFiles.size).toBe(1);
    lstatCallsForFile = 0;
    statForFile = fakeStats("file", 300, 2);
    fireDir("rename", "a.ts");
    expect(lstatCallsForFile).toBe(2);
    expect(openFiles.size).toBe(1);
    expect([...openFiles][0]).not.toBe(firstHandle);
    expect(errors).toEqual([]);
  });

  it("releases file watches omitted from the next map, below a new exclusion, or on close", async () => {
    const subDir = join(root, "sub");
    const a = join(root, "a.ts");
    const b = join(subDir, "b.ts");
    const openFiles = new Map<AbsolutePath, DirWatchHandle>();

    const backend = createDirBackend({
      watch: (path) => {
        const handle: DirWatchHandle = {
          close: () => {
            if (openFiles.get(path) === handle) openFiles.delete(path);
          },
          on: () => handle,
        };
        if (path === a || path === b) openFiles.set(path, handle);
        return handle;
      },
      lstatSync: (path) => {
        if (path === root) return fakeStats("dir", 1, 3);
        if (path === subDir) return fakeStats("dir", 2, 2);
        if (path === a) return fakeStats("file", 10, 2);
        if (path === b) return fakeStats("file", 20, 2);
        return undefined;
      },
      readdirSync: (path) => {
        if (path === root) return [fakeDirent("a.ts", "file"), fakeDirent("sub", "dir")];
        if (path === subDir) return [fakeDirent("b.ts", "file")];
        return [];
      },
    });

    const { listener, errors } = makeListener();
    const spec: WatchSpec = { root, excluded: [], extraFiles: [] };
    sub = await backend.watch(spec, listener);

    sub.watchFiles?.(
      new Map([
        [a, 10],
        [b, 20],
      ]),
    );
    expect([...openFiles.keys()].sort()).toEqual([a, b].sort());

    // Omitting `a` from the next map releases `a` and keeps `b`.
    sub.watchFiles?.(new Map([[b, 20]]));
    expect([...openFiles.keys()]).toEqual([b]);

    // Excluding `sub` releases `b` below it.
    await sub.update({ root, excluded: [subDir], extraFiles: [] });
    expect(openFiles.size).toBe(0);

    // Re-adding `a` then closing releases `a`.
    sub.watchFiles?.(new Map([[a, 10]]));
    expect([...openFiles.keys()]).toEqual([a]);
    await sub.close();
    sub = null;
    expect(openFiles.size).toBe(0);
    expect(errors).toEqual([]);
  });

  it("candidatesForReconcile records hard-linked regular files (including under linked dirs) with no extra lstat", async () => {
    const repo = makeRepo();
    try {
      const outside = join(repo.root, "../outside-link");
      mkdirSync(outside, { recursive: true });
      const linkedTarget = join(repo.root, "../linked-dir");
      mkdirSync(linkedTarget, { recursive: true });

      const aAbs = join(repo.root, "src/a.ts");
      linkSync(aAbs, join(outside, "a-hard.ts"));

      const extFile = join(linkedTarget, "shared.ts");
      writeFileSync(extFile, "shared\n");
      linkSync(extFile, join(outside, "shared-hard.ts"));
      symlinkSync(linkedTarget, join(repo.root, "ext"));

      const lstatCounts = new Map<string, number>();
      const countingLstat = (p: AbsolutePath): Stats => {
        lstatCounts.set(p, (lstatCounts.get(p) ?? 0) + 1);
        return nodeLstatSync(p);
      };

      const res = await candidatesForReconcile(
        {
          root: repo.root,
          exclusions: new Exclusions({ root: repo.root, excluded: [], extraFiles: [] }),
          extraFiles: new Set<RelativePath>(),
          trackedPaths: () => ["src/a.ts", "src/lib/b.ts", "ext"],
          lstatSync: countingLstat,
        },
        [],
      );

      expect(res.hardLinked.get("src/a.ts")).toBe(nodeLstatSync(aAbs).ino);
      expect(res.hardLinked.get("ext/shared.ts")).toBe(nodeLstatSync(extFile).ino);
      expect(res.hardLinked.has("src/lib/b.ts")).toBe(false);
      expect(res.hardLinked.has("ext")).toBe(false);
      // Each file was lstat'ed exactly once by the pass.
      expect(lstatCounts.get(aAbs)).toBe(1);
      expect(lstatCounts.get(join(repo.root, "ext/shared.ts"))).toBe(1);

      // Async fallback path (slow first lstat trips StatChunks.fellBack) still records hardLinked.
      let now = 0;
      const slowFallback = await candidatesForReconcile(
        {
          root: repo.root,
          exclusions: new Exclusions({ root: repo.root, excluded: [], extraFiles: [] }),
          extraFiles: new Set<RelativePath>(),
          trackedPaths: () => ["src/lib/b.ts", "src/a.ts", "ext"],
          clock: () => now,
          lstatSync: (p) => {
            now += 25;
            return nodeLstatSync(p);
          },
        },
        [],
      );
      expect(slowFallback.hardLinked.get("src/a.ts")).toBe(nodeLstatSync(aAbs).ino);
      expect(slowFallback.hardLinked.get("ext/shared.ts")).toBe(nodeLstatSync(extFile).ino);
      expect(slowFallback.hardLinked.has("src/lib/b.ts")).toBe(false);
    } finally {
      repo.cleanup();
    }
  });
});

describe.runIf(process.platform === "linux")(
  "hard-linked files on dirBackend",
  { timeout: 30_000 },
  () => {
    let root: string;
    let cleanup: () => void;
    let log: BatchLog;
    let tracked: Set<string>;
    let errors: Error[];
    let feed: ChangeFeed | null;

    const startFeed = async (backend = dirBackend) => {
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
      log.clear();
    };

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
    });

    it("a write through a hard link outside the tree is noticed by the watch", async () => {
      const outside = join(root, "../outside-a.ts");
      linkSync(join(root, "src/a.ts"), outside);
      await startFeed();

      const edited = "written through outside link\n";
      writeFileSync(outside, edited);

      await waitWatchSizes({ "src/a.ts": edited.length });
      expect(feed?.passesStarted).toBe(1);
      expect(errors).toEqual([]);
    });

    it("a file that gains its second link after the start is watched from the next pass", async () => {
      await startFeed();

      // Hard link made from outside the tree: directory watch hears neither the link nor writes through it.
      const outside = join(root, "../gained-a.ts");
      linkSync(join(root, "src/a.ts"), outside);

      writeFileSync(outside, "before next pass\n");
      await delay(400);
      expect(log.watchPaths()).toEqual([]);
      expect(feed?.passesStarted).toBe(1);

      // The next reconciliation pass reads nlink > 1 and arms the file watch before emitting its batch.
      let watchedAtBatchEmit = false;
      const beforePass = inotifyWatches();
      await feed?.reconcile("interval");
      watchedAtBatchEmit = inotifyWatches() > beforePass;
      expect(watchedAtBatchEmit).toBe(true);
      expect(feed?.passesStarted).toBe(2);

      log.clear();
      const after = "written through gained link after pass\n";
      writeFileSync(outside, after);

      await waitWatchSizes({ "src/a.ts": after.length });
      expect(feed?.passesStarted).toBe(2);
      expect(errors).toEqual([]);
    });

    it("a file whose count returns to 1 is released", async () => {
      const outside = join(root, "../drop-a.ts");
      linkSync(join(root, "src/a.ts"), outside);

      const before = inotifyWatches();
      await startFeed();
      // Fixture `basic` has 3 watched dirs (root, src, src/lib; out/ is excluded) + 1 hard-linked file.
      const dirs = 3;
      expect(inotifyWatches() - before).toBe(dirs + 1);

      unlinkSync(outside);
      await waitFor(() => inotifyWatches() - before === dirs, WATCH_TIMEOUT_MS);

      await delay(200);
      log.clear();
      const after = "still noticed by dir watch\n";
      writeFileSync(join(root, "src/a.ts"), after);
      await waitWatchSizes({ "src/a.ts": after.length });
      expect(feed?.passesStarted).toBe(1);
      expect(errors).toEqual([]);
    });

    it("a deleted hard-linked file is released", async () => {
      const outside = join(root, "../delete-a.ts");
      linkSync(join(root, "src/a.ts"), outside);

      const before = inotifyWatches();
      await startFeed();
      const dirs = 3;
      expect(inotifyWatches() - before).toBe(dirs + 1);

      rmSync(join(root, "src/a.ts"));
      await waitFor(
        () =>
          log.findWatch("src/a.ts")?.candidate.stat === null && inotifyWatches() - before === dirs,
        WATCH_TIMEOUT_MS,
      );

      await delay(200);
      log.clear();
      // Writing to the surviving outside link (old inode) must not wake the feed.
      writeFileSync(outside, "write to detached old inode\n");
      await delay(350);
      expect(log.watchPaths()).toEqual([]);
      expect(feed?.passesStarted).toBe(1);
      expect(errors).toEqual([]);
    });

    it("an atomic save over a hard-linked name moves or drops the watch and a later write is noticed", async () => {
      // Part 1: ordinary atomic save (new inode has nlink === 1) drops the stale file watch.
      const outsideOld = join(root, "../atomic-old.ts");
      linkSync(join(root, "src/a.ts"), outsideOld);

      const before = inotifyWatches();
      await startFeed();
      const dirs = 3;
      expect(inotifyWatches() - before).toBe(dirs + 1);

      const saved = "atomic save single-link\n";
      writeFileSync(join(root, "src/.a.ts.tmp.1"), saved);
      renameSync(join(root, "src/.a.ts.tmp.1"), join(root, "src/a.ts"));

      await waitWatchSizes({ "src/a.ts": saved.length });
      await waitFor(() => inotifyWatches() - before === dirs, WATCH_TIMEOUT_MS);

      await delay(200);
      log.clear();
      writeFileSync(outsideOld, "write to old inode after atomic save\n");
      await delay(300);
      expect(log.watchPaths()).toEqual([]);

      const afterSingle = "later write after single-link atomic save\n";
      writeFileSync(join(root, "src/a.ts"), afterSingle);
      await waitWatchSizes({ "src/a.ts": afterSingle.length });
      expect(feed?.passesStarted).toBe(1);

      // Part 2: atomic replace with another hard-linked inode (nlink === 2) moves the watch to the new inode.
      const outsideLink1 = join(root, "../atomic-hl-1.ts");
      linkSync(join(root, "src/a.ts"), outsideLink1);
      await feed?.reconcile("interval");
      expect(inotifyWatches() - before).toBe(dirs + 1);
      log.clear();

      const outsideLink2 = join(root, "../atomic-hl-2.ts");
      const moved = "atomic save hard-linked replacement\n";
      writeFileSync(outsideLink2, moved);
      linkSync(outsideLink2, join(root, "src/.a.ts.tmp.2"));
      renameSync(join(root, "src/.a.ts.tmp.2"), join(root, "src/a.ts"));

      await waitWatchSizes({ "src/a.ts": moved.length });
      expect(inotifyWatches() - before).toBe(dirs + 1);

      await delay(200);
      log.clear();
      // Old inode no longer triggers watch batches.
      writeFileSync(outsideLink1, "old inode write ignored\n");
      await delay(300);
      expect(log.watchPaths()).toEqual([]);

      // New inode's outside link triggers a watch batch.
      const laterMoved = "later write through moved hard link\n";
      writeFileSync(outsideLink2, laterMoved);
      await waitWatchSizes({ "src/a.ts": laterMoved.length });
      expect(feed?.passesStarted).toBe(2);
      expect(errors).toEqual([]);
    });

    it("a file reported by its own watch and its directory's is one path in one batch", async () => {
      const outside = join(root, "../dup-a.ts");
      linkSync(join(root, "src/a.ts"), outside);
      await startFeed();

      const edited = "in-place edit hitting both watches\n";
      writeFileSync(join(root, "src/a.ts"), edited);

      await waitWatchSizes({ "src/a.ts": edited.length });
      await delay(300);

      const watchBatches = log.batches.filter((b) => b.trigger === "watch");
      expect(watchBatches).toHaveLength(1);
      const hits = watchBatches[0]?.paths.filter((p) => p.path === "src/a.ts") ?? [];
      expect(hits).toHaveLength(1);
      expect(hits[0]?.stat?.size).toBe(edited.length);
      expect(errors).toEqual([]);
    });

    it("a refused file watch gives no second note", async () => {
      const outsideA = join(root, "../refused-a.ts");
      const outsideB = join(root, "../refused-b.ts");
      linkSync(join(root, "src/a.ts"), outsideA);
      linkSync(join(root, "src/lib/b.ts"), outsideB);

      let refuseFiles: "ENOSPC" | "EMFILE" | null = "ENOSPC";
      let fileWatchAttempts = 0;

      const backend = createDirBackend({
        watch: (path, options, listener) => {
          const st = nodeLstatSync(path, { throwIfNoEntry: false });
          if (st?.isFile()) {
            fileWatchAttempts += 1;
            if (refuseFiles !== null) throw limitError(refuseFiles);
          }
          return nodeWatch(path, options, listener);
        },
      });

      await startFeed(backend);
      // Start pass attempted both hard-linked files; feed emitted one watch-limit note.
      await delay(200);
      const attemptsAfterStart = fileWatchAttempts;
      expect(attemptsAfterStart).toBeGreaterThanOrEqual(2);
      expect(errors).toHaveLength(1);
      expect(errors[0]?.message).toContain("fs.inotify.max_user_watches");

      // Next pass retries refused file watches (not recorded) and gives no second note on EMFILE.
      refuseFiles = "EMFILE";
      await feed?.reconcile("interval");
      await delay(200);
      expect(fileWatchAttempts).toBeGreaterThan(attemptsAfterStart);
      expect(errors).toHaveLength(1);

      // Once watches succeed again, the next pass arms the file watches and outside writes arrive.
      refuseFiles = null;
      await feed?.reconcile("interval");
      log.clear();
      const after = "recovered after limit cleared\n";
      writeFileSync(outsideA, after);
      await waitWatchSizes({ "src/a.ts": after.length });
      expect(errors).toHaveLength(1);
    });

    it("a failed hard-link file watch gives one note per feed across two paths, replacement inode, and omission and re-add", async () => {
      const aAbs = join(root, "src/a.ts");
      const bAbs = join(root, "src/lib/b.ts");
      const outsideA = join(root, "../eacces-a.ts");
      const outsideB = join(root, "../eacces-b.ts");
      linkSync(aAbs, outsideA);
      linkSync(bAbs, outsideB);

      let attempts = 0;
      const backend = createDirBackend({
        watch: (path, options, listener) => {
          const st = nodeLstatSync(path, { throwIfNoEntry: false });
          if (st?.isFile()) {
            attempts += 1;
            throw Object.assign(new Error("EACCES: permission denied, watch"), { code: "EACCES" });
          }
          return nodeWatch(path, options, listener);
        },
      });

      await startFeed(backend);
      // Wait for the single dropped-events pass queued by the first failure to settle.
      await waitFor(() => (feed?.passesStarted ?? 0) >= 2, WATCH_TIMEOUT_MS);
      await delay(100);

      // Both failed paths were attempted at start, neither looped on the follow-up pass, and only
      // one note was emitted for the whole feed.
      expect(attempts).toBe(2);
      expect(errors).toHaveLength(1);
      expect(errors[0]?.message).toBe("EACCES: permission denied, watch");

      // Another reconcile with unchanged inodes does not retry the failed inodes.
      await feed?.reconcile("interval");
      expect(attempts).toBe(2);
      expect(errors).toHaveLength(1);

      // Atomically replace `src/a.ts` with a new hard-linked inode: retried, still one note.
      const outsideA2 = join(root, "../eacces-a2.ts");
      writeFileSync(outsideA2, "replaced hard-linked inode\n");
      linkSync(outsideA2, join(root, "src/.a.ts.tmp"));
      renameSync(join(root, "src/.a.ts.tmp"), aAbs);
      await feed?.reconcile("interval");
      await delay(100);
      expect(attempts).toBe(3);
      expect(errors).toHaveLength(1);

      // Drop `src/lib/b.ts` back to nlink 1 (omitted from map), reconcile, then re-link (re-added):
      // retried, still one note.
      unlinkSync(outsideB);
      await feed?.reconcile("interval");
      const outsideB2 = join(root, "../eacces-b2.ts");
      linkSync(bAbs, outsideB2);
      await feed?.reconcile("interval");
      await delay(100);
      expect(attempts).toBe(4);
      expect(errors).toHaveLength(1);
    });

    it("a hard-link file watch handle's asynchronous error gives one note per feed while unrelated backend errors still report each time", async () => {
      const aAbs = join(root, "src/a.ts");
      const bAbs = join(root, "src/lib/b.ts");
      linkSync(aAbs, join(root, "../async-a.ts"));
      linkSync(bAbs, join(root, "../async-b.ts"));

      const errorHandlers = new Map<AbsolutePath, (error: Error) => void>();
      let failFileWatchWith: Error | null = null;

      const backend = createDirBackend({
        watch: (path, options, listener) => {
          const st = nodeLstatSync(path, { throwIfNoEntry: false });
          if (st?.isFile() && failFileWatchWith !== null) {
            throw failFileWatchWith;
          }
          const real = nodeWatch(path, options, listener);
          return {
            close: () => real.close(),
            on: (event, cb) => {
              if (event === "error") errorHandlers.set(path, cb);
              return real.on(event, cb);
            },
          };
        },
      });

      await startFeed(backend);
      expect(errors).toEqual([]);
      expect(errorHandlers.has(aAbs)).toBe(true);
      expect(errorHandlers.has(bAbs)).toBe(true);
      expect(errorHandlers.has(root)).toBe(true);

      // First asynchronous error from a file watch handle gives one note and triggers a pass.
      const passesBefore = feed?.passesStarted ?? 0;
      errorHandlers.get(aAbs)?.(
        Object.assign(new Error("EIO: file watch failed"), { code: "EIO" }),
      );
      await waitFor(() => (feed?.passesStarted ?? 0) > passesBefore, WATCH_TIMEOUT_MS);
      expect(errors).toHaveLength(1);
      expect(errors[0]?.message).toBe("EIO: file watch failed");

      // Later asynchronous errors (same handle and second file handle) give no further note or pass.
      const passesAfterFirst = feed?.passesStarted ?? 0;
      errorHandlers.get(aAbs)?.(Object.assign(new Error("EIO: second error"), { code: "EIO" }));
      errorHandlers.get(bAbs)?.(Object.assign(new Error("EACCES: other file"), { code: "EACCES" }));
      await delay(100);
      expect(errors).toHaveLength(1);
      expect(feed?.passesStarted).toBe(passesAfterFirst);

      // A subsequent synchronous file watch failure on a replacement inode also gives no second note.
      failFileWatchWith = Object.assign(new Error("EACCES: sync fail"), { code: "EACCES" });
      const outsideA2 = join(root, "../async-a2.ts");
      writeFileSync(outsideA2, "new hard-linked inode\n");
      linkSync(outsideA2, join(root, "src/.a.ts.tmp"));
      renameSync(join(root, "src/.a.ts.tmp"), aAbs);
      await feed?.reconcile("interval");
      await delay(100);
      expect(errors).toHaveLength(1);

      // An unrelated backend error (on the root directory watch) is still reported every time.
      errorHandlers.get(root)?.(new Error("unrelated dir error 1"));
      errorHandlers.get(root)?.(new Error("unrelated dir error 2"));
      await delay(100);
      expect(errors.map((e) => e.message)).toEqual([
        "EIO: file watch failed",
        "unrelated dir error 1",
        "unrelated dir error 2",
      ]);

      // Watch-limit errors (ENOSPC/EMFILE) keep their own independent once-only note rule.
      failFileWatchWith = limitError("ENOSPC");
      const outsideA3 = join(root, "../async-a3.ts");
      writeFileSync(outsideA3, "third hard-linked inode\n");
      linkSync(outsideA3, join(root, "src/.a.ts.tmp3"));
      renameSync(join(root, "src/.a.ts.tmp3"), aAbs);
      await feed?.reconcile("interval");
      await delay(100);
      expect(errors).toHaveLength(4);
      expect(errors[3]?.message).toContain("fs.inotify.max_user_watches");

      // A second watch-limit error gives no further watch-limit note.
      await feed?.reconcile("interval");
      await delay(100);
      expect(errors).toHaveLength(4);
    });

    it("the watch count of a tree with one hard-linked file is directories plus one", async () => {
      // Small temporary tree: `basic` has 3 watched directories (root, src, src/lib; `out/` is
      // excluded) and 4 watched files. Adding 16 files brings it to 3 dirs and 20 files, with 1
      // file hard-linked outside the tree.
      const dirs = 3;
      for (let i = 0; i < 8; i++) {
        writeFileSync(join(root, "src", `f${i}.ts`), `export const s = ${i};\n`);
        writeFileSync(join(root, "src/lib", `f${i}.ts`), `export const l = ${i};\n`);
      }
      git(root, "add", ".");
      git(root, "commit", "-q", "-m", "add 16 files");
      linkSync(join(root, "src/a.ts"), join(root, "../count-link.ts"));

      const before = inotifyWatches();
      await startFeed();
      expect(inotifyWatches() - before).toBe(dirs + 1);
      expect(errors).toEqual([]);
    });

    it("hands watchFiles to the subscription before emitting the pass batch, and skips when closed", async () => {
      const order: string[] = [];
      const inner = dirBackend;
      let watchFilesCalls = 0;
      const spyBackend = {
        name: inner.name,
        async watch(spec: WatchSpec, listener: WatchListener) {
          const real = await inner.watch(spec, listener);
          return {
            update: (next: WatchSpec) => real.update(next),
            watchFiles: (files: ReadonlyMap<AbsolutePath, number>) => {
              watchFilesCalls += 1;
              order.push(`watchFiles:${files.size}`);
              real.watchFiles?.(files);
            },
            close: () => real.close(),
          };
        },
      };

      const outside = join(root, "../order-a.ts");
      linkSync(join(root, "src/a.ts"), outside);

      let closeOnTracked = false;
      feed = createChangeFeed({
        root,
        backend: spyBackend,
        onBatch: () => {
          order.push("onBatch");
        },
        onError: (error) => errors.push(error),
        trackedPaths: () => {
          if (closeOnTracked) void feed?.close();
          return tracked;
        },
        timings: { reconcileIntervalMs: 600_000 },
      });
      await feed.start();
      expect(order).toEqual(["watchFiles:1", "onBatch"]);

      // Closing while a reconciliation pass is running skips watchFiles and onBatch.
      const callsBeforeClose = watchFilesCalls;
      const orderBeforeClose = order.length;
      closeOnTracked = true;
      await feed.reconcile("interval");
      await feed.close();
      feed = null;
      expect(watchFilesCalls).toBe(callsBeforeClose);
      expect(order.length).toBe(orderBeforeClose);
      expect(errors).toEqual([]);
    });
  },
);
