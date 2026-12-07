import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { claimRepo, fileName, side } from "./claims-fixture.js";

/*
 * Row 018-86 (spec 018 D14 as amended 2026-12-07): an async closure walk
 * (`resolveClosures`) tells `onListsChanged` once, after the walk, with
 * each changed file once, not once per file while the walk still awaits
 * the runner. A daemon's reader decoded the whole kept export on each of
 * those calls: 234 times in 5 minutes over a walk of 1,434 files. A walk
 * that throws part way still tells the files it already keyed, once.
 */

const SLOW = { timeout: 30_000 } as const;
const COUNT = 12;

/** The calls `onListsChanged` received, and how many each walk's runner call saw before it. */
function recorder() {
  const calls: (readonly TestFileRef[])[] = [];
  return { calls, onListsChanged: (refs: readonly TestFileRef[]) => void calls.push([...refs]) };
}

/** A walk whose runner answers each closure on a later turn, noting how many calls came before it. */
function slowWalk(s: ReturnType<typeof side>, calls: readonly unknown[]): number[] {
  const seen: number[] = [];
  s.runner.closure = async (testFile: TestFileRef) => {
    seen.push(calls.length);
    await sleep(1);
    return { testFile, paths: [testFile.path] };
  };
  return seen;
}

const ids = (refs: readonly TestFileRef[]) => refs.map(testFileId).sort();
const all = Array.from({ length: COUNT }, (_, i) => testFileId({ project: "", path: fileName(i) }));

describe("an async closure walk's list changes (row 018-86)", SLOW, () => {
  it("are told once, after the walk, each file once", async () => {
    const { main } = claimRepo(COUNT);
    const r = recorder();
    const s = side(main, { count: COUNT, onListsChanged: r.onListsChanged });
    const seen = slowWalk(s, r.calls);
    await s.scheduler.start();
    await s.quiet();
    expect(seen).toHaveLength(COUNT);
    // No call while the walk still ran: each runner call saw none before it.
    expect(seen).toEqual(Array.from({ length: COUNT }, () => 0));
    expect(r.calls).toHaveLength(1);
    expect(ids(r.calls[0] ?? [])).toEqual(all.slice().sort());
  });

  it("are told once for the files already keyed when the walk throws part way", async () => {
    const { main } = claimRepo(COUNT);
    const r = recorder();
    // The walk's store write fails: every list is keyed, none stored.
    const wrap = (store: Store): Store =>
      new Proxy(store, {
        get(target, prop, receiver) {
          if (prop !== "testFiles") return Reflect.get(target, prop, receiver);
          return new Proxy(target.testFiles, {
            get(files, name, inner) {
              if (name !== "put") return Reflect.get(files, name, inner);
              return () => {
                throw new Error("disk full");
              };
            },
          });
        },
      });
    const s = side(main, { count: COUNT, onListsChanged: r.onListsChanged, wrap });
    const seen = slowWalk(s, r.calls);
    await expect(s.scheduler.start()).rejects.toThrow("disk full");
    expect(seen).toEqual(Array.from({ length: COUNT }, () => 0));
    expect(r.calls).toHaveLength(1);
    expect(ids(r.calls[0] ?? [])).toEqual(all.slice().sort());
  });

  it("are told at once when no walk runs: a single list set outside one", async () => {
    const { main } = claimRepo(COUNT);
    const r = recorder();
    const s = side(main, { count: COUNT, onListsChanged: r.onListsChanged });
    await s.scheduler.start();
    await s.quiet();
    const before = r.calls.length;
    // A revision that changes one file's list re-walks it through the revision's runner part.
    s.runner.closure = async (testFile: TestFileRef) => ({
      testFile,
      paths: testFile.path === fileName(0) ? [testFile.path, fileName(1)] : [testFile.path],
    });
    writeFileSync(join(main, fileName(0)), "// file 0 edited\n");
    await s.batch(fileName(0));
    await s.quiet();
    const after = r.calls.slice(before);
    expect(after.length).toBeGreaterThanOrEqual(1);
    expect(after.flat().map(testFileId)).toContain(all[0]);
  });
});
