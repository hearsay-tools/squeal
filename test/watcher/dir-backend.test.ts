import {
  type Dirent,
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
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type {
  WatchHint,
  WatchListener,
  WatchSpec,
  WatchSubscription,
} from "../../src/core/types/watcher.js";
import { createDirBackend, dirBackend } from "../../src/core/watcher/dir-backend.js";
import { STAT_CHUNK_MS } from "../../src/core/watcher/stat-chunks.js";
import { delay, git, waitFor } from "./helpers.js";

const DIR_BACKEND_SOURCE = fileURLToPath(
  new URL("../../src/core/watcher/dir-backend.ts", import.meta.url),
);

function makeTempTree(): { root: AbsolutePath; cleanup: () => void } {
  const parent = realpathSync(mkdtempSync(join(tmpdir(), "squeal-dir-backend-")));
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

function fakeStats(kind: "file" | "dir", ino: number): Stats {
  return {
    ino,
    isDirectory: () => kind === "dir",
    isFile: () => kind === "file",
    isSymbolicLink: () => false,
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

describe("dir-backend (unit & injected seams)", () => {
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

  it("exposes name 'dir' on dirBackend and createDirBackend", () => {
    expect(dirBackend.name).toBe("dir");
    expect(createDirBackend().name).toBe("dir");
  });

  it("the event's lstat is the one that decides the hint", async () => {
    const callbacks = new Map<AbsolutePath, (event: string, name: string | null) => void>();
    const openDirs = new Set<AbsolutePath>();
    const log: string[] = [];
    const state = new Map<AbsolutePath, Stats | undefined>([
      [root, fakeStats("dir", 1)],
      [join(root, "known.txt"), fakeStats("file", 2)],
      [join(root, "sub"), fakeStats("dir", 10)],
    ]);
    const listings = new Map<AbsolutePath, readonly Dirent[]>([
      [root, [fakeDirent("known.txt", "file"), fakeDirent("sub", "dir")]],
      [join(root, "sub"), []],
    ]);

    const backend = createDirBackend({
      watch(dir, _opts, listener) {
        callbacks.set(dir, listener);
        openDirs.add(dir);
        return {
          close: () => {
            openDirs.delete(dir);
          },
          on: () => {},
        };
      },
      lstatSync(path) {
        log.push(`lstat:${path}`);
        return state.get(path);
      },
      readdirSync(dir) {
        return listings.get(dir) ?? [];
      },
    });

    const hints: WatchHint[] = [];
    const errors: Error[] = [];
    sub = await backend.watch(
      { root, excluded: [], extraFiles: [] },
      {
        onHints: (batch) => {
          for (const h of batch) {
            hints.push(h);
            log.push(`hint:${h.kind}:${h.path}`);
          }
        },
        onDropped: () => {},
        onError: (e) => errors.push(e),
      },
    );

    // Clear start-scan log entries; now pin every named-event branch.
    log.length = 0;
    const emitRoot = callbacks.get(root);
    expect(emitRoot).toBeDefined();

    // 1. Unknown file present at lstat -> single lstat before add hint.
    const added = join(root, "added.txt");
    state.set(added, fakeStats("file", 3));
    emitRoot?.("rename", "added.txt");
    expect(log).toEqual([`lstat:${added}`, `hint:add:${added}`]);

    // 2. Unknown file already gone at lstat -> single lstat, no hint.
    log.length = 0;
    const ghost = join(root, "ghost.txt");
    emitRoot?.("rename", "ghost.txt");
    expect(log).toEqual([`lstat:${ghost}`]);

    // 3. Known file still present (even on a "rename" event) -> single lstat before change hint.
    log.length = 0;
    const known = join(root, "known.txt");
    emitRoot?.("rename", "known.txt");
    expect(log).toEqual([`lstat:${known}`, `hint:change:${known}`]);

    // 4. Known file gone (even on a "change" event) -> single lstat before unlink hint.
    log.length = 0;
    state.delete(known);
    emitRoot?.("change", "known.txt");
    expect(log).toEqual([`lstat:${known}`, `hint:unlink:${known}`]);

    // 5. Known directory with a new inode -> re-watches and lists the replacement directory.
    log.length = 0;
    const subDir = join(root, "sub");
    const replacementChild = join(subDir, "fresh.txt");
    state.set(subDir, fakeStats("dir", 99));
    state.set(replacementChild, fakeStats("file", 100));
    listings.set(subDir, [fakeDirent("fresh.txt", "file")]);
    emitRoot?.("rename", "sub");
    expect(log).toEqual([
      `lstat:${subDir}`,
      `hint:change:${subDir}`,
      `hint:add:${replacementChild}`,
    ]);
    expect(openDirs.has(subDir)).toBe(true);
    expect(errors).toEqual([]);
  });

  it("a directory created and filled between its watch and its listing is reported once, by the listing", async () => {
    const watchOrder: AbsolutePath[] = [];
    const aDir = join(root, "a");
    const bDir = join(aDir, "b");
    const fFile = join(bDir, "f.txt");
    let injected = false;

    const backend = createDirBackend({
      watch(dir, options, listener) {
        watchOrder.push(dir);
        return nodeWatch(dir, options, listener);
      },
      readdirSync(dir, options) {
        if (dir === aDir && !injected) {
          injected = true;
          // Watch on `a` was already armed before `readdirSync(a)` ran.
          expect(watchOrder).toContain(aDir);
          mkdirSync(bDir, { recursive: true });
          writeFileSync(fFile, "created after arm\n");
        }
        return nodeReaddirSync(dir, options);
      },
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);

    mkdirSync(aDir);
    await waitFor(() => hints.some((h) => h.path === fFile));
    // Give any queued inotify event on `a` for `b` time to arrive and be ignored as duplicate.
    await delay(150);

    expect(injected).toBe(true);
    expect(hints.filter((h) => h.path === bDir)).toEqual([{ path: bDir, kind: "add" }]);
    expect(hints.filter((h) => h.path === fFile)).toEqual([{ path: fFile, kind: "add" }]);

    // Confirm `b`'s watch is active for later writes.
    writeFileSync(fFile, "edited later\n");
    await waitFor(() => hints.some((h) => h.path === fFile && h.kind === "change"));
    expect(errors).toEqual([]);
  });

  it("a directory removed while its listing runs is forgotten with no error", async () => {
    const open = new Map<AbsolutePath, number>();
    const doomed = join(root, "doomed");
    let removedDuringRead = false;

    const backend = createDirBackend({
      watch(dir, options, listener) {
        open.set(dir, (open.get(dir) ?? 0) + 1);
        const w = nodeWatch(dir, options, listener);
        let closed = false;
        return {
          close: () => {
            if (!closed) {
              closed = true;
              open.set(dir, (open.get(dir) ?? 1) - 1);
            }
            w.close();
          },
          on: (event, cb) => w.on(event, cb),
        };
      },
      readdirSync(dir, options) {
        if (dir === doomed && !removedDuringRead) {
          removedDuringRead = true;
          rmSync(doomed, { recursive: true, force: true });
        }
        return nodeReaddirSync(dir, options);
      },
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);

    mkdirSync(doomed);
    await waitFor(() => removedDuringRead);
    await delay(100);

    expect(errors).toEqual([]);
    expect(open.get(doomed) ?? 0).toBe(0);

    // Because `doomed` was forgotten, recreating it later reports `add` cleanly.
    hints.length = 0;
    mkdirSync(doomed);
    await waitFor(() => hints.some((h) => h.path === doomed && h.kind === "add"));
    expect(errors).toEqual([]);
  });

  it("an exclusion added while events for that directory are pending gives no hint below it and closes its watches", async () => {
    const dir = join(root, "ignored-soon");
    const nested = join(dir, "sub");
    const file = join(nested, "f.txt");
    mkdirSync(nested, { recursive: true });
    writeFileSync(file, "v1\n");

    const open = new Map<AbsolutePath, number>();
    const pending: Array<() => void> = [];
    let holdEvents = false;

    const backend = createDirBackend({
      watch(target, options, listener) {
        open.set(target, (open.get(target) ?? 0) + 1);
        const w = nodeWatch(target, options, (event, name) => {
          if (holdEvents) {
            pending.push(() => listener(event, name));
          } else {
            listener(event, name);
          }
        });
        let closed = false;
        return {
          close: () => {
            if (!closed) {
              closed = true;
              open.set(target, (open.get(target) ?? 1) - 1);
            }
            w.close();
          },
          on: (event, cb) => w.on(event, cb),
        };
      },
    });

    const { listener, hints, errors } = makeListener();
    const spec: WatchSpec = { root, excluded: [], extraFiles: [] };
    sub = await backend.watch(spec, listener);
    expect(open.get(dir)).toBe(1);
    expect(open.get(nested)).toBe(1);

    // Queue real events for the directory while holding delivery, then exclude it.
    holdEvents = true;
    writeFileSync(file, "v2\n");
    await waitFor(() => pending.length > 0);

    await sub.update({ root, excluded: [dir], extraFiles: [] });

    // Both watches under the newly excluded path are closed immediately.
    expect(open.get(dir)).toBe(0);
    expect(open.get(nested)).toBe(0);

    // Flushing the buffered events and writing again produce no hints below `dir`.
    holdEvents = false;
    for (const deliver of pending) deliver();
    writeFileSync(file, "v3\n");
    await delay(100);

    expect(hints.filter((h) => h.path === dir || h.path.startsWith(`${dir}/`))).toEqual([]);
    expect(errors).toEqual([]);

    // Re-including `dir` via update re-arms watches in place (pins `include`'s lstat).
    await sub.update(spec);
    expect(open.get(dir)).toBe(1);
    expect(open.get(nested)).toBe(1);
    expect(hints.filter((h) => h.path.startsWith(`${dir}/`))).toEqual([]);
    writeFileSync(file, "v4\n");
    await waitFor(() => hints.some((h) => h.path === file && h.kind === "change"));
  });

  it("an abort during the start scan leaves no watch open and calls no listener after it", async () => {
    for (let i = 0; i < 8; i++) {
      mkdirSync(join(root, `d${i}`), { recursive: true });
    }

    let now = 0;
    let openCount = 0;
    let createdCount = 0;
    const handles: Array<{
      dir: AbsolutePath;
      fire: (event: string, name: string | null) => void;
      error: (err: Error) => void;
    }> = [];
    const controller = new AbortController();

    const backend = createDirBackend({
      clock: () => now,
      watch(dir, _options, listener) {
        createdCount += 1;
        openCount += 1;
        let closed = false;
        let onErr: ((err: Error) => void) | undefined;
        handles.push({
          dir,
          fire: listener,
          error: (err) => onErr?.(err),
        });
        return {
          close: () => {
            if (!closed) {
              closed = true;
              openCount -= 1;
            }
          },
          on: (_event, cb) => {
            onErr = cb;
          },
        };
      },
      readdirSync(dir, options) {
        // Advance past STAT_CHUNK_MS after 2 directories so the scan yields before finishing.
        now += STAT_CHUNK_MS / 2;
        return nodeReaddirSync(dir, options);
      },
    });

    const { listener, hints, errors, dropped } = makeListener();
    const starting = backend.watch({ root, excluded: [], extraFiles: [] }, listener, {
      signal: controller.signal,
    });
    // Abort on the first yield between chunks (after root + first chunk have been armed).
    setImmediate(() => controller.abort());
    sub = await starting;

    expect(createdCount).toBeGreaterThan(0);
    expect(createdCount).toBeLessThan(9);
    expect(openCount).toBe(0);

    // Even if a previously armed handle fires after abort, no listener call follows.
    for (const h of handles) {
      h.fire("change", "late.txt");
      h.error(new Error("late error"));
    }
    expect(hints).toEqual([]);
    expect(errors).toEqual([]);
    expect(dropped).toEqual([]);
  });

  it("a pre-aborted signal opens no watches and calls no listener", async () => {
    let created = 0;
    const controller = new AbortController();
    controller.abort();

    const backend = createDirBackend({
      watch(dir, options, listener) {
        created += 1;
        return nodeWatch(dir, options, listener);
      },
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener, {
      signal: controller.signal,
    });
    expect(created).toBe(0);
    expect(hints).toEqual([]);
    expect(errors).toEqual([]);
  });

  it("the start scan yields once the bound passed", async () => {
    for (let i = 0; i < 5; i++) {
      mkdirSync(join(root, `d${i}`), { recursive: true });
    }

    let now = 0;
    const timeline: string[] = [];
    const backend = createDirBackend({
      clock: () => now,
      readdirSync(dir, options) {
        timeline.push(`scan:${dir}`);
        // Advance half the chunk bound per dir so the bound passes after 2 dirs.
        now += STAT_CHUNK_MS / 2;
        return nodeReaddirSync(dir, options);
      },
    });

    const { listener, errors } = makeListener();
    const starting = backend.watch({ root, excluded: [], extraFiles: [] }, listener);
    setImmediate(() => {
      timeline.push("immediate");
    });
    sub = await starting;

    const immediateIndex = timeline.indexOf("immediate");
    expect(immediateIndex).toBeGreaterThan(0);
    expect(immediateIndex).toBeLessThan(timeline.length - 1);
    expect(errors).toEqual([]);
  });

  it("an edit in a directory listed before a yield gives a hint during the start", async () => {
    const dirA = join(root, "a");
    const fileA = join(dirA, "f.txt");
    mkdirSync(dirA, { recursive: true });
    writeFileSync(fileA, "initial\n");
    for (let i = 0; i < 6; i++) {
      mkdirSync(join(root, `z${i}`), { recursive: true });
    }

    let now = 0;
    let listedA = false;
    let editedA = false;
    let startResolved = false;
    let hintDuringStart = false;

    const backend = createDirBackend({
      clock: () => now,
      readdirSync(dir, options) {
        const list = [...nodeReaddirSync(dir, options)].sort((x, y) =>
          x.name.localeCompare(y.name),
        );
        if (dir === dirA) {
          listedA = true;
        } else if (listedA && !editedA) {
          editedA = true;
          writeFileSync(fileA, "edited during start\n");
          // Exceed STAT_CHUNK_MS so the queue yields on setImmediate right after this dir.
          now += STAT_CHUNK_MS;
        } else if (editedA) {
          // Keep yielding on remaining dirs so the poll phase delivers the inotify event.
          now += STAT_CHUNK_MS;
        }
        return list;
      },
    });

    const hints: WatchHint[] = [];
    const errors: Error[] = [];
    const starting = backend.watch(
      { root, excluded: [], extraFiles: [] },
      {
        onHints: (batch) => {
          hints.push(...batch);
          if (!startResolved && batch.some((h) => h.path === fileA && h.kind === "change")) {
            hintDuringStart = true;
          }
        },
        onDropped: () => {},
        onError: (e) => errors.push(e),
      },
    );
    sub = await starting;
    startResolved = true;

    expect(editedA).toBe(true);
    expect(hintDuringStart).toBe(true);
    expect(errors).toEqual([]);
  });

  it("a wide flat directory yields inside its listing once the chunk bound passes", async () => {
    // Part A: review B2 reproducer — 25 synthetic file entries in one flat directory, each
    // advancing the clock by 2 ms in `isDirectory()` (50 ms total = 5 chunks).
    let now = 0;
    let processed = 0;
    let processedAtImmediate: number | null = null;
    let elapsedAtImmediate: number | null = null;
    const entries: Dirent[] = Array.from({ length: 25 }, (_, i) => ({
      name: `f${i}.ts`,
      isDirectory: () => {
        processed += 1;
        now += 2;
        return false;
      },
      isFile: () => true,
      isSymbolicLink: () => false,
    })) as unknown as Dirent[];

    const backend = createDirBackend({
      clock: () => now,
      watch: () => ({ close: () => {}, on: () => {} }),
      lstatSync: () => fakeStats("dir", 1),
      readdirSync: () => entries,
    });

    const { listener, errors } = makeListener();
    setImmediate(() => {
      processedAtImmediate = processed;
      elapsedAtImmediate = now;
    });
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);

    expect(processedAtImmediate).toBe(5);
    expect(elapsedAtImmediate).toBe(STAT_CHUNK_MS);
    expect(processed).toBe(25);
    expect(errors).toEqual([]);
    await sub.close();
    sub = null;

    // Part B: filtering work is included in the elapsed budget even when every entry is ignored.
    let filterNow = 0;
    let inspected = 0;
    let inspectedAtImmediate: number | null = null;
    const excludedPaths = Array.from({ length: 25 }, (_, i) => join(root, `ignored-${i}.ts`));
    const ignoredEntries: Dirent[] = Array.from({ length: 25 }, (_, i) => ({
      get name() {
        inspected += 1;
        filterNow += 2;
        return `ignored-${i}.ts`;
      },
      isDirectory: () => false,
      isFile: () => true,
      isSymbolicLink: () => false,
    })) as unknown as Dirent[];

    const filterBackend = createDirBackend({
      clock: () => filterNow,
      watch: () => ({ close: () => {}, on: () => {} }),
      lstatSync: () => fakeStats("dir", 1),
      readdirSync: () => ignoredEntries,
    });

    const filterListener = makeListener();
    setImmediate(() => {
      inspectedAtImmediate = inspected;
    });
    sub = await filterBackend.watch(
      { root, excluded: excludedPaths, extraFiles: [] },
      filterListener.listener,
    );

    expect(inspectedAtImmediate).toBe(5);
    expect(inspected).toBe(25);
    expect(filterListener.errors).toEqual([]);
  });

  it("an abort while a directory listing is half consumed stops the listing and leaves no watch open", async () => {
    let now = 0;
    let processed = 0;
    let openCount = 0;
    let rootFire: ((event: string, name: string | null) => void) | undefined;
    let rootErr: ((err: Error) => void) | undefined;
    const controller = new AbortController();

    const entries: Dirent[] = Array.from({ length: 25 }, (_, i) => ({
      name: `f${i}.ts`,
      isDirectory: () => {
        processed += 1;
        now += 2;
        return false;
      },
      isFile: () => true,
      isSymbolicLink: () => false,
    })) as unknown as Dirent[];

    const backend = createDirBackend({
      clock: () => now,
      watch(_dir, _opts, cb) {
        openCount += 1;
        rootFire = cb;
        let closed = false;
        return {
          close: () => {
            if (!closed) {
              closed = true;
              openCount -= 1;
            }
          },
          on: (_event, onErr) => {
            rootErr = onErr;
          },
        };
      },
      lstatSync: () => fakeStats("dir", 1),
      readdirSync: () => entries,
    });

    const { listener, hints, errors, dropped } = makeListener();
    setImmediate(() => controller.abort());
    const starting = backend.watch({ root, excluded: [], extraFiles: [] }, listener, {
      signal: controller.signal,
    });
    sub = await starting;

    expect(processed).toBe(5);
    expect(openCount).toBe(0);

    rootFire?.("change", "f0.ts");
    rootErr?.(new Error("late error"));
    expect(hints).toEqual([]);
    expect(errors).toEqual([]);
    expect(dropped).toEqual([]);
  });

  it("an edit while a directory listing is half consumed gives a hint during the start", async () => {
    let now = 0;
    let processed = 0;
    let startResolved = false;
    let rootFire: ((event: string, name: string | null) => void) | undefined;
    const f0 = join(root, "f0.ts");
    const f20 = join(root, "f20.ts");

    const state = new Map<AbsolutePath, Stats>([[root, fakeStats("dir", 1)]]);
    const entries: Dirent[] = Array.from({ length: 25 }, (_, i) => {
      const name = `f${i}.ts`;
      state.set(join(root, name), fakeStats("file", i + 10));
      return {
        name,
        isDirectory: () => {
          processed += 1;
          now += 2;
          return false;
        },
        isFile: () => true,
        isSymbolicLink: () => false,
      } as unknown as Dirent;
    });

    const backend = createDirBackend({
      clock: () => now,
      watch(_dir, _opts, cb) {
        rootFire = cb;
        return { close: () => {}, on: () => {} };
      },
      lstatSync: (path) => state.get(path),
      readdirSync: () => entries,
    });

    const duringStart: WatchHint[] = [];
    const hints: WatchHint[] = [];
    const errors: Error[] = [];
    let processedAtEdit = -1;

    setImmediate(() => {
      processedAtEdit = processed;
      // Edit both an entry already consumed (f0.ts) and one not yet consumed (f20.ts).
      rootFire?.("change", "f0.ts");
      rootFire?.("change", "f20.ts");
    });

    sub = await backend.watch(
      { root, excluded: [], extraFiles: [] },
      {
        onHints: (batch) => {
          hints.push(...batch);
          if (!startResolved) duringStart.push(...batch);
        },
        onDropped: () => {},
        onError: (e) => errors.push(e),
      },
    );
    startResolved = true;

    expect(processedAtEdit).toBe(5);
    expect(duringStart).toEqual([
      { path: f0, kind: "change" },
      { path: f20, kind: "add" },
    ]);
    // Resuming the listing skipped f20.ts (already tracked by the event) and emitted no extra hints.
    expect(hints).toEqual(duringStart);
    expect(processed).toBe(24);

    // Subsequent edit on f20.ts sees it as known and emits change.
    hints.length = 0;
    rootFire?.("change", "f20.ts");
    expect(hints).toEqual([{ path: f20, kind: "change" }]);
    expect(errors).toEqual([]);
  });

  it("a refused watch reports its error once per directory and the scan goes on", async () => {
    const blocked = join(root, "blocked");
    const emfile = join(root, "emfile");
    const healthy = join(root, "healthy");
    const healthyFile = join(healthy, "ok.txt");
    mkdirSync(join(blocked, "child"), { recursive: true });
    mkdirSync(emfile, { recursive: true });
    mkdirSync(healthy, { recursive: true });
    writeFileSync(healthyFile, "v1\n");

    let rootCallback: ((event: string, name: string | null) => void) | undefined;
    const backend = createDirBackend({
      watch(dir, options, listener) {
        if (dir === blocked) {
          throw Object.assign(new Error("watch ENOSPC"), { code: "ENOSPC" });
        }
        if (dir === emfile) {
          throw Object.assign(new Error("watch EMFILE"), { code: "EMFILE" });
        }
        if (dir === root) rootCallback = listener;
        return nodeWatch(dir, options, listener);
      },
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);

    expect(errors.map((e) => (e as NodeJS.ErrnoException).code)).toEqual(["ENOSPC", "EMFILE"]);

    // A nameless rescan on root re-encounters `blocked` and `emfile` without reporting again.
    rootCallback?.("rename", null);
    await delay(50);
    expect(errors).toHaveLength(2);

    // Healthy directories were still watched and emit hints.
    writeFileSync(healthyFile, "v2\n");
    await waitFor(() => hints.some((h) => h.path === healthyFile && h.kind === "change"));
  });

  it("nameless event rescans an existing directory and unlinks a vanished one", async () => {
    const subDir = join(root, "sub");
    mkdirSync(subDir, { recursive: true });
    const callbacks = new Map<AbsolutePath, (event: string, name: string | null) => void>();
    const open = new Set<AbsolutePath>();

    const backend = createDirBackend({
      watch(dir, _options, listener) {
        callbacks.set(dir, listener);
        open.add(dir);
        return {
          close: () => {
            open.delete(dir);
          },
          on: () => {},
        };
      },
    });

    const { listener, hints, errors } = makeListener();
    sub = await backend.watch({ root, excluded: [], extraFiles: [] }, listener);

    // Nameless event on existing directory discovers newly written file via rescan.
    const lateFile = join(subDir, "late.txt");
    writeFileSync(lateFile, "hello\n");
    callbacks.get(subDir)?.("rename", null);
    await waitFor(() => hints.some((h) => h.path === lateFile && h.kind === "add"));

    // Nameless event after directory disappears unlinks and closes its watch.
    rmSync(subDir, { recursive: true, force: true });
    callbacks.get(subDir)?.("rename", null);
    expect(hints.some((h) => h.path === subDir && h.kind === "unlink")).toBe(true);
    expect(open.has(subDir)).toBe(false);
    expect(errors).toEqual([]);
  });

  it("no recursion of the scan runs outside the chunked queue", () => {
    const source = readFileSync(DIR_BACKEND_SOURCE, "utf8");
    const callMatches = [...source.matchAll(/\bthis\.scanFolder\s*\(/g)];
    expect(callMatches).toHaveLength(1);

    const runDrainStart = source.indexOf("private async runDrain(");
    const runDrainEnd = source.indexOf("private forget(", runDrainStart);
    expect(runDrainStart).toBeGreaterThan(-1);
    expect(runDrainEnd).toBeGreaterThan(runDrainStart);

    const callIndex = callMatches[0]?.index ?? -1;
    expect(callIndex).toBeGreaterThan(runDrainStart);
    expect(callIndex).toBeLessThan(runDrainEnd);

    // The single scanFolder call sits inside the queue loop after the chunk yield check.
    const drainBody = source.slice(runDrainStart, runDrainEnd);
    const yieldIdx = drainBody.indexOf("chunks.yieldTurn()");
    const scanIdx = drainBody.indexOf("this.scanFolder(");
    expect(yieldIdx).toBeGreaterThan(-1);
    expect(scanIdx).toBeGreaterThan(yieldIdx);

    // scanFolder never calls itself, and addEntry never calls itself or scanFolder.
    const scanDefStart = source.indexOf("private scanFolder(");
    const addDefStart = source.indexOf("private addEntry(", scanDefStart);
    const addEntryEnd = source.indexOf("private onFolderEvent(", addDefStart);
    const scanBody = source.slice(scanDefStart, addDefStart);
    const addBody = source.slice(addDefStart, addEntryEnd);
    expect(scanBody).not.toMatch(/\bthis\.scanFolder\s*\(/);
    expect(addBody).not.toMatch(/\bthis\.scanFolder\s*\(/);
    expect(addBody).not.toMatch(/\bthis\.addEntry\s*\(/);
  });
});

describe.runIf(process.platform === "linux")("dir-backend (real Linux fs.watch)", () => {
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

  it("emits hints for in-place write, add, unlink, and rename of a file and a directory", async () => {
    const existing = join(root, "a.txt");
    const dirOld = join(root, "dir-old");
    const dirOldNested = join(dirOld, "deep");
    writeFileSync(existing, "v1\n");
    mkdirSync(dirOldNested, { recursive: true });
    writeFileSync(join(dirOldNested, "inside.txt"), "one\n");

    const { listener, hints, errors } = makeListener();
    sub = await dirBackend.watch({ root, excluded: [], extraFiles: [] }, listener);

    // In-place write
    writeFileSync(existing, "v2\n");
    await waitFor(() => hints.some((h) => h.path === existing && h.kind === "change"));

    // Add
    const created = join(root, "new.txt");
    writeFileSync(created, "hi\n");
    await waitFor(() => hints.some((h) => h.path === created && h.kind === "add"));

    // Rename file
    const renamedFile = join(root, "moved.txt");
    renameSync(created, renamedFile);
    await waitFor(
      () =>
        hints.some((h) => h.path === created && h.kind === "unlink") &&
        hints.some((h) => h.path === renamedFile && h.kind === "add"),
    );

    // Unlink file
    unlinkSync(renamedFile);
    await waitFor(() => hints.some((h) => h.path === renamedFile && h.kind === "unlink"));

    // Rename directory with subdirectories, then write inside the renamed subtree
    const dirNew = join(root, "dir-new");
    const movedInside = join(dirNew, "deep", "inside.txt");
    renameSync(dirOld, dirNew);
    await waitFor(
      () =>
        hints.some((h) => h.path === dirOld && h.kind === "unlink") &&
        hints.some((h) => h.path === dirNew && h.kind === "add") &&
        hints.some((h) => h.path === movedInside && h.kind === "add"),
    );

    writeFileSync(movedInside, "two\n");
    await waitFor(() => hints.some((h) => h.path === movedInside && h.kind === "change"));
    expect(errors).toEqual([]);
  });

  it("never hints a nested repository's files, before or after git init", async () => {
    // Pre-existing nested repository
    const preNested = join(root, "pre-nested");
    mkdirSync(preNested, { recursive: true });
    git(preNested, "init", "-q");
    writeFileSync(join(preNested, "old.txt"), "v1\n");

    // Directory that becomes a nested repository after start
    const laterNested = join(root, "later-nested");
    mkdirSync(join(laterNested, "sub"), { recursive: true });
    writeFileSync(join(laterNested, "sub", "seed.txt"), "seed\n");

    const { listener, hints, errors } = makeListener();
    sub = await dirBackend.watch({ root, excluded: [], extraFiles: [] }, listener);

    writeFileSync(join(preNested, "new.txt"), "ignored\n");
    git(laterNested, "init", "-q");
    await waitFor(() => hints.some((h) => h.path === join(laterNested, ".git")));

    writeFileSync(join(laterNested, "inside.txt"), "ignored\n");
    writeFileSync(join(laterNested, "sub", "deep.txt"), "ignored\n");
    // Sentinel edit outside both nested repos proves events have been flushed.
    const sentinel = join(root, "sentinel.txt");
    writeFileSync(sentinel, "ok\n");
    await waitFor(() => hints.some((h) => h.path === sentinel && h.kind === "add"));
    await delay(100);

    const leaked = hints.filter(
      (h) =>
        (h.path.startsWith(`${preNested}/`) && h.path !== join(preNested, ".git")) ||
        (h.path.startsWith(`${laterNested}/`) && h.path !== join(laterNested, ".git")),
    );
    expect(leaked).toEqual([]);
    expect(errors).toEqual([]);
  });

  it("watches extraFiles in excluded directories through their parent directory, filtered by name", async () => {
    const dist = join(root, "dist");
    const extra = join(dist, "generated.ts");
    const sibling = join(dist, "other.ts");
    mkdirSync(dist, { recursive: true });
    writeFileSync(extra, "export const a = 1;\n");
    writeFileSync(sibling, "export const b = 1;\n");

    const { listener, hints, errors } = makeListener();
    sub = await dirBackend.watch({ root, excluded: [dist], extraFiles: [extra] }, listener);

    // Unrelated sibling in the excluded dir produces no hint.
    writeFileSync(sibling, "export const b = 2;\n");
    // In-place write to extra file produces change.
    writeFileSync(extra, "export const a = 2;\n");
    await waitFor(() => hints.some((h) => h.path === extra && h.kind === "change"));

    // Atomic save over extra file still produces change (parent dir watch survives rename).
    hints.length = 0;
    const tmp = join(dist, "generated.ts.tmp");
    writeFileSync(tmp, "export const a = 3;\n");
    renameSync(tmp, extra);
    await waitFor(() => hints.some((h) => h.path === extra && h.kind === "change"));

    // Unlink of extra file produces unlink.
    hints.length = 0;
    unlinkSync(extra);
    await waitFor(() => hints.some((h) => h.path === extra && h.kind === "unlink"));

    expect(hints.some((h) => h.path === sibling)).toBe(false);
    expect(errors).toEqual([]);
  });

  it("watch count on a small tree equals its directories and never follows symlinks", async () => {
    // 3 subdirectories + root = 4 directories; 20 files across them.
    for (let d = 0; d < 3; d++) {
      const dir = join(root, `d${d}`);
      mkdirSync(dir, { recursive: true });
      for (let f = 0; f < 6; f++) {
        writeFileSync(join(dir, `f${f}.txt`), `${d}-${f}\n`);
      }
    }
    writeFileSync(join(root, "top1.txt"), "1\n");
    writeFileSync(join(root, "top2.txt"), "2\n");

    // External directory with 4 nested subdirectories linked into root: must not be watched.
    const external = join(root, "../external-target");
    for (let i = 0; i < 4; i++) {
      mkdirSync(join(external, `ext${i}`), { recursive: true });
      writeFileSync(join(external, `ext${i}`, "x.txt"), "x\n");
    }
    const linkPath = join(root, "linked-dir");
    symlinkSync(external, linkPath);

    const { listener, hints, errors } = makeListener();
    const before = inotifyWatches();
    sub = await dirBackend.watch({ root, excluded: [], extraFiles: [] }, listener);
    const held = inotifyWatches() - before;

    // Exactly root + d0 + d1 + d2 = 4 watches (0 for the 20 files, 0 for the symlink target).
    expect(held).toBe(4);

    // Unlinking the symlink itself is hinted.
    unlinkSync(linkPath);
    await waitFor(() => hints.some((h) => h.path === linkPath && h.kind === "unlink"));

    await sub.close();
    sub = null;
    expect(inotifyWatches() - before).toBe(0);
    expect(errors).toEqual([]);
  });

  it("re-watches a directory replaced by another directory under the same name", async () => {
    const target = join(root, "swap");
    const staged = join(root, "../staged-swap");
    mkdirSync(target, { recursive: true });
    writeFileSync(join(target, "old.txt"), "old\n");
    mkdirSync(staged, { recursive: true });
    writeFileSync(join(staged, "new.txt"), "new\n");
    const oldIno = nodeLstatSync(target).ino;

    const { listener, hints, errors } = makeListener();
    sub = await dirBackend.watch({ root, excluded: [], extraFiles: [] }, listener);

    rmSync(target, { recursive: true, force: true });
    renameSync(staged, target);
    expect(nodeLstatSync(target).ino).not.toBe(oldIno);

    const newFile = join(target, "new.txt");
    await waitFor(() => hints.some((h) => h.path === newFile));

    // A later write inside the replaced directory is watched through the new inode's watch.
    writeFileSync(newFile, "updated\n");
    await waitFor(() => hints.some((h) => h.path === newFile && h.kind === "change"));
    expect(errors).toEqual([]);
  });
});
