import { existsSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import type { CheckId } from "../../src/core/types/check.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import {
  type CatchUpFile,
  type CatchUpRunner,
  type CatchUpSide,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { keyOf, pendingOf } from "./dormant-fixture.js";

/*
 * Issues 117 and 348 (row 011-485): a test file whose own path the stat
 * cache knows absent is never queued or run while the runner's listing has
 * not retired it: the listing is late, or it fails. A failed listing is a
 * state (spec 001 D5): the files are unknown until a later listing works,
 * and that one retires the gone file. A file that comes back runs as any
 * edited file, and a file on disk that fails to load still fails.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const check = (path: string): CheckId => ({
  kind: "test",
  project: "",
  testPath: path,
  fullName: "runs",
});

/** How the runner's listing answers. */
interface Listing {
  fails: boolean;
  /** Resolves the listing calls held until it does; `null`: none held. */
  held: Promise<void> | null;
}

/**
 * `runner` listing the files on disk under `root`, as `listing` says; a
 * run of a file gone from disk fails, as Vitest's `ERR_MODULE_NOT_FOUND`.
 */
function onDisk(runner: CatchUpRunner, root: string, listing: Listing): RunnerAdapter {
  runner.beforeRun = (files) => {
    for (const file of files) {
      if (!existsSync(join(root, file.path))) runner.failing.add(file.path);
    }
  };
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "testFiles") {
        return async () => {
          await listing.held;
          if (listing.fails) throw new Error("listing failed");
          return (await target.testFiles()).filter((ref) => existsSync(join(root, ref.path)));
        };
      }
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => value.apply(target, args) as unknown;
    },
  }) as RunnerAdapter;
}

async function keyedSide() {
  const repo = catchUpRepo(FILES, ["docs/foo.md"]);
  const listing: Listing = { fails: false, held: null };
  const s = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    wrapRunner: (runner) => onDisk(runner, repo.main, listing),
  });
  await s.scheduler.start();
  await s.scheduler.requestFullSuite();
  await expect.poll(() => s.current(A) && s.current(B), { timeout: 20_000 }).toBe(true);
  await s.rest();
  s.runner.runs.length = 0;
  return { side: s, listing };
}

/** Hands the scheduler the batch a watcher sees for `paths` as they are on disk now. */
async function batch(s: CatchUpSide, ...paths: string[]): Promise<void> {
  const candidates = await statCandidates(paths, createFsHasher(s.root, "sha1"));
  await s.scheduler.handleBatch({ trigger: "watch", paths: candidates });
}

const ran = (s: CatchUpSide) => s.runner.runs.flatMap((run) => run.files.map((file) => file.path));
const fails = (s: CatchUpSide, path: string) =>
  s.store.transitions.history(s.worktreeId, check(path)).filter((t) => t.to === "fail");
const rowOf = (s: CatchUpSide, path: string) =>
  s.store.testFileKeys.list(s.worktreeId).some((row) => row.testFile.path === path);

describe("a test file gone from disk before its listing retires it (issues 117, 348)", {
  timeout: 60_000,
}, () => {
  it("a late listing: the gone file never runs, and the listing retires it", async () => {
    const { side: s, listing } = await keyedSide();
    let release = () => {};
    listing.held = new Promise((resolve) => {
      release = resolve;
    });
    rmSync(join(s.root, A));
    await batch(s, A);
    expect(pendingOf(s), "nothing queued while the listing waits").toEqual([]);
    release();
    listing.held = null;
    await s.rest();
    expect(ran(s)).toEqual([]);
    expect(fails(s, A)).toEqual([]);
    expect(rowOf(s, A), "retired").toBe(false);
  });

  it("a failed listing: nothing runs, the files are unknown, the next listing retires it", async () => {
    const { side: s, listing } = await keyedSide();
    listing.fails = true;
    rmSync(join(s.root, A));
    await batch(s, A);
    await s.rest();
    expect(ran(s), "the gone file never ran").toEqual([]);
    expect(fails(s, A)).toEqual([]);
    expect(pendingOf(s), "nothing queued").toEqual([]);
    expect(s.current(B), "a failed listing leaves B unknown").toBe(false);

    listing.fails = false;
    await s.edit("watch", "src/other.ts");
    await expect.poll(() => s.current(B), { timeout: 20_000 }).toBe(true);
    await s.rest();
    expect(rowOf(s, A), "the working listing retired A").toBe(false);
    expect(ran(s)).toEqual([B]);
    expect(fails(s, A)).toEqual([]);
  });

  it("a gone file that comes back before any listing runs as an edited file", async () => {
    const { side: s, listing } = await keyedSide();
    listing.fails = true;
    const text = `// ${A}\n`;
    rmSync(join(s.root, A));
    await batch(s, A);
    await s.rest();
    expect(ran(s)).toEqual([]);

    listing.fails = false;
    writeFileSync(join(s.root, A), `${text}// back\n`);
    await batch(s, A);
    await expect.poll(() => s.current(A), { timeout: 20_000 }).toBe(true);
    await s.rest();
    expect(ran(s)).toEqual([A]);
    expect(keyOf(s, A)).not.toBeNull();
    expect(fails(s, A)).toEqual([]);
  });

  it("a file on disk that fails to load still fails", async () => {
    const { side: s } = await keyedSide();
    s.runner.failing.add(B);
    await s.edit("watch", "src/other.ts");
    await expect.poll(() => fails(s, B).length, { timeout: 20_000 }).toBe(1);
  });

  it("a forced-queued file deleted before it starts is dequeued and never runs", async () => {
    const repo = catchUpRepo(FILES, ["docs/foo.md"]);
    const listing: Listing = { fails: false, held: null };
    const s = catchUpSide(repo, repo.main, {
      files: FILES,
      hostSlots: 4,
      tierSize: 1,
      backlogTierSize: 1,
      wrapRunner: (runner) => onDisk(runner, repo.main, listing),
    });
    await s.scheduler.start();
    await s.scheduler.requestFullSuite();
    await expect.poll(() => s.current(A) && s.current(B), { timeout: 20_000 }).toBe(true);
    await s.rest();
    s.runner.runs.length = 0;

    // Hold the one-file lane while the second file stays forced-queued behind it.
    let releaseListing = () => {};
    s.runner.hold();
    let gonePath = "";
    try {
      await s.scheduler.requestFullSuite({ force: true });
      await expect.poll(() => s.runner.active, { timeout: 20_000 }).toBe(1);
      listing.held = new Promise((resolve) => {
        releaseListing = resolve;
      });
      const queued = s.store.testFileKeys
        .list(s.worktreeId)
        .find((row) => row.pending === "queued");
      expect(queued, "one file is forced-queued behind the running tier").toBeDefined();
      gonePath = queued?.testFile.path as string;
      rmSync(join(s.root, gonePath));
      await batch(s, gonePath);
      expect(
        s.store.testFileKeys
          .list(s.worktreeId)
          .filter((row) => row.testFile.path === gonePath && row.pending !== null),
        "forced gone file leaves the queue on deletion",
      ).toEqual([]);
    } finally {
      releaseListing();
      listing.held = null;
      s.runner.release();
    }
    await s.rest();
    expect(fails(s, gonePath)).toEqual([]);
    expect(rowOf(s, gonePath), "retired").toBe(false);
  });
});
