import {
  appendFileSync,
  linkSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type {
  WatcherBackend,
  WatchHint,
  WatchListener,
  WatchOptions,
  WatchSpec,
  WatchSubscription,
} from "../../src/core/types/watcher.js";
import { dirBackend } from "../../src/core/watcher/dir-backend.js";
import { LinkedWatches } from "../../src/core/watcher/linked-watch.js";
import { delay, makeRepo, waitFor } from "./helpers.js";

/** A backend that records every subscription and rejects the calls named in `failing`. */
class FakeBackend implements WatcherBackend {
  readonly specs: WatchSpec[] = [];
  readonly updates: WatchSpec[] = [];
  readonly closed: number[] = [];
  readonly failing = new Set<number>();
  readonly failingUpdates = new Set<number>();

  constructor(readonly name: WatcherBackend["name"] = "parcel") {}

  async watch(spec: WatchSpec, _listener: WatchListener): Promise<WatchSubscription> {
    const call = this.specs.length;
    this.specs.push(spec);
    if (this.failing.has(call)) throw new Error("transient subscription failure");
    return {
      update: async (next) => {
        const updateCall = this.updates.length;
        this.updates.push(next);
        if (this.failingUpdates.has(updateCall)) throw new Error("transient update failure");
      },
      close: async () => void this.closed.push(call),
    };
  }
}

/** This process's inotify watches on Linux. */
function inotifyWatches(): number {
  let count = 0;
  for (const fd of readdirSync("/proc/self/fdinfo")) {
    let info: string;
    try {
      info = readFileSync(join("/proc/self/fdinfo", fd), "utf8");
    } catch {
      continue;
    }
    count += info.split("\n").filter((line) => line.startsWith("inotify wd:")).length;
  }
  return count;
}

/*
 * Task 001-304 (reviews/wave-13ao.md S1): a replacement subscription that
 * rejects leaves the installed watch and its exclusions as they were, so the
 * next update tries the replacement again.
 */
describe("a linked target's replacement subscription", () => {
  let root: string;
  let target: string;
  let cleanup: () => void;
  let backend: FakeBackend;
  let hints: WatchHint[];
  let errors: Error[];
  let watches: LinkedWatches;

  beforeEach(() => {
    ({ root, cleanup } = makeRepo());
    target = join(root, "../ext/lib");
    mkdirSync(join(target, "gen"), { recursive: true });
    writeFileSync(join(target, "gen/a.ts"), "x\n");
    writeFileSync(join(target, ".gitignore"), "gen/\n");
    symlinkSync(target, join(root, "lib"));
    backend = new FakeBackend();
    hints = [];
    errors = [];
    watches = new LinkedWatches(root, backend, {
      onHints: (batch) => hints.push(...batch),
      onDropped: () => {},
      onError: (error) => errors.push(error),
    });
  });
  afterEach(async () => {
    await watches.close();
    cleanup();
  });

  it("is retried at the next update after it fails, then holds the new exclusions", async () => {
    const links = new Map([["lib", target]]);
    await watches.update(links);
    expect(backend.specs.map((s) => s.excluded)).toEqual([[join(target, "gen")]]);

    rmSync(join(target, ".gitignore"));
    backend.failing.add(1);
    await watches.update(links);
    expect(errors.map((e) => e.message)).toEqual(["transient subscription failure"]);
    expect(backend.closed).toEqual([]);
    expect(hints).toEqual([]);

    await watches.update(links);
    expect(backend.specs.map((s) => s.excluded)).toEqual([[join(target, "gen")], [], []]);
    expect(backend.closed).toEqual([0]);
    expect(hints).toEqual([{ path: join(root, "lib/gen"), kind: "unknown" }]);

    await watches.update(links);
    expect(backend.specs).toHaveLength(3);
  });

  it("retries an in-place update on dir after it fails without replacing the subscription", async () => {
    await watches.close();
    backend = new FakeBackend("dir");
    watches = new LinkedWatches(root, backend, {
      onHints: (batch) => hints.push(...batch),
      onDropped: () => {},
      onError: (error) => errors.push(error),
    });
    const links = new Map([["lib", target]]);
    await watches.update(links);
    expect(backend.specs.map((s) => s.excluded)).toEqual([[join(target, "gen")]]);

    rmSync(join(target, ".gitignore"));
    backend.failingUpdates.add(0);
    await watches.update(links);
    expect(errors.map((e) => e.message)).toEqual(["transient update failure"]);
    expect(backend.specs).toHaveLength(1);
    expect(backend.closed).toEqual([]);
    expect(hints).toEqual([]);

    await watches.update(links);
    expect(backend.specs).toHaveLength(1);
    expect(backend.updates.map((s) => s.excluded)).toEqual([[], []]);
    expect(backend.closed).toEqual([]);
    expect(hints).toEqual([{ path: join(root, "lib/gen"), kind: "unknown" }]);

    await watches.update(links);
    expect(backend.updates).toHaveLength(2);
  });
});

describe("a linked target's in-place exclusion update on dir (spec 025 Wave 9)", () => {
  let root: string;
  let target: string;
  let cleanup: () => void;
  let hints: WatchHint[];
  let errors: Error[];
  let watches: LinkedWatches | null;

  beforeEach(() => {
    ({ root, cleanup } = makeRepo());
    target = join(root, "../ext/lib");
    mkdirSync(join(target, "src"), { recursive: true });
    mkdirSync(join(target, "gen/sub"), { recursive: true });
    writeFileSync(join(target, "src/a.ts"), "export const a = 1;\n");
    writeFileSync(join(target, "gen/a.ts"), "export const g = 1;\n");
    writeFileSync(join(target, "gen/sub/b.ts"), "export const b = 1;\n");
    symlinkSync(target, join(root, "lib"));
    hints = [];
    errors = [];
    watches = null;
  });
  afterEach(async () => {
    await watches?.close();
    cleanup();
    expect(errors).toEqual([]);
  });

  it("an exclusion under a linked directory changes its watches in place, no second subscription", async () => {
    let watchCalls = 0;
    let updateCalls = 0;
    let closeCalls = 0;
    const spyBackend: WatcherBackend = {
      name: dirBackend.name,
      async watch(spec: WatchSpec, listener: WatchListener, options?: WatchOptions) {
        watchCalls += 1;
        const sub = await dirBackend.watch(spec, listener, options);
        return {
          async update(next: WatchSpec) {
            updateCalls += 1;
            await sub.update(next);
          },
          async close() {
            closeCalls += 1;
            await sub.close();
          },
        };
      },
    };

    watches = new LinkedWatches(root, spyBackend, {
      onHints: (batch) => hints.push(...batch),
      onDropped: () => {},
      onError: (error) => errors.push(error),
    });

    const links = new Map([["lib", target]]);
    const beforeWatch = process.platform === "linux" ? inotifyWatches() : 0;
    await watches.update(links);
    expect(watchCalls).toBe(1);
    expect(updateCalls).toBe(0);
    expect(closeCalls).toBe(0);
    if (process.platform === "linux") {
      // target, src, gen, gen/sub = 4 directories watched.
      expect(inotifyWatches() - beforeWatch).toBe(4);
    }

    // Adding an exclusion updates the existing subscription in place and releases gen/ and gen/sub/.
    writeFileSync(join(target, ".gitignore"), "gen/\n");
    await watches.update(links);
    expect(watchCalls).toBe(1);
    expect(updateCalls).toBe(1);
    expect(closeCalls).toBe(0);
    if (process.platform === "linux") {
      // Only target and src remain watched.
      expect(inotifyWatches() - beforeWatch).toBe(2);
    }

    hints = [];
    appendFileSync(join(target, "gen/sub/b.ts"), "ignored\n");
    appendFileSync(join(target, "src/a.ts"), "watched\n");
    await waitFor(() => hints.some((h) => h.path === join(root, "lib/src/a.ts")));
    await delay(150);
    expect(hints.some((h) => h.path.startsWith(join(root, "lib/gen")))).toBe(false);

    // Removing the exclusion re-watches gen/ in place and emits the freed directory hint.
    hints = [];
    writeFileSync(join(target, ".gitignore"), "\n");
    await watches.update(links);
    expect(watchCalls).toBe(1);
    expect(updateCalls).toBe(2);
    expect(closeCalls).toBe(0);
    expect(hints).toContainEqual({ path: join(root, "lib/gen"), kind: "unknown" });
    if (process.platform === "linux") {
      expect(inotifyWatches() - beforeWatch).toBe(4);
    }
  });

  it("routes watchFiles per target with alias mapping, respects exclusions, and clears omitted files", async () => {
    symlinkSync(target, join(root, "lib-alias"));
    const targetSrc = join(target, "src/a.ts");
    const outside = join(root, "../ext/outside-src-a.ts");
    linkSync(targetSrc, outside);
    const ino = lstatSync(targetSrc).ino;

    const received: ReadonlyMap<string, number>[] = [];
    const spyBackend: WatcherBackend = {
      name: dirBackend.name,
      async watch(spec: WatchSpec, listener: WatchListener, options?: WatchOptions) {
        const sub = await dirBackend.watch(spec, listener, options);
        return {
          update: (next: WatchSpec) => sub.update(next),
          watchFiles: (files) => {
            received.push(new Map(files));
            sub.watchFiles?.(files);
          },
          close: () => sub.close(),
        };
      },
    };

    watches = new LinkedWatches(root, spyBackend, {
      onHints: (batch) => hints.push(...batch),
      onDropped: () => {},
      onError: (error) => errors.push(error),
    });

    const links = new Map([
      ["lib", target],
      ["lib-alias", target],
    ]);
    const beforeWatch = process.platform === "linux" ? inotifyWatches() : 0;
    await watches.update(links);

    watches.watchFiles(
      new Map([
        ["lib/src/a.ts", ino],
        ["lib-alias/src/a.ts", ino],
      ]),
    );
    expect(received).toEqual([new Map([[targetSrc, ino]])]);
    if (process.platform === "linux") {
      // 4 dirs + 1 file watch shared by both aliases.
      expect(inotifyWatches() - beforeWatch).toBe(5);
    }

    hints = [];
    appendFileSync(outside, "via hard link\n");
    await waitFor(
      () =>
        hints.some((h) => h.path === join(root, "lib/src/a.ts") && h.kind === "change") &&
        hints.some((h) => h.path === join(root, "lib-alias/src/a.ts") && h.kind === "change"),
    );

    // Passing an empty map clears the target's file watch.
    watches.watchFiles(new Map());
    expect(received.at(-1)).toEqual(new Map());
    if (process.platform === "linux") {
      expect(inotifyWatches() - beforeWatch).toBe(4);
    }
  });
});
