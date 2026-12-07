import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { fileName } from "../scheduler/claims-fixture.js";
import { dormantOf, freshClone } from "./dormant-import-kit.js";

/*
 * Row 018-86 (spec 018 D14 as amended 2026-12-07): a dormant worktree
 * holds CI's import, re-keyed over the lists it keyed by at start; an edit
 * wakes its runner, whose baseline walks each file's closure again, and
 * each list changed. Squawk's 0.1.774 daemons walked 1,434 files so after
 * a shared module gained an export, and decoded the whole kept export
 * (100 MB of JSON) every 3 to 4 files: 234 times in 5 minutes. The walk
 * now tells the reader once, and the reader re-keys the changed files from
 * the kept export once.
 */

const SLOW = { timeout: 60_000 } as const;
const COUNT = 8;

describe("a woken dormant worktree's walk with a held import (row 018-86)", SLOW, () => {
  it("re-keys every changed list from the kept export once, not once per file", async () => {
    const { dev } = await freshClone(COUNT);
    const a = await dormantOf(dev, COUNT);
    await a.imported();
    const rekeys = () => a.logs.filter((l) => l.includes("files whose list changed here"));
    expect(rekeys()).toEqual([]);
    // Each file's closure now holds the next file too, and answers on a later turn.
    a.d.runner.closure = async (testFile: TestFileRef) => {
      await sleep(2);
      const index = Number(/(\d+)/.exec(testFile.path)?.[1] ?? 0);
      return { testFile, paths: [testFile.path, fileName((index + 1) % COUNT)] };
    };
    // No stored list any more, as a changed shared module leaves none proven: the wake walks every file.
    for (let i = 0; i < COUNT; i++) a.d.store.testFiles.remove({ project: "", path: fileName(i) });
    writeFileSync(join(dev, fileName(0)), "// file 0 edited\n");
    await a.d.batch(fileName(0));
    await a.d.quiet();
    expect(a.wakes(), "the edit woke the runner").toBe(1);
    await a.reader.reader.idle();
    await a.d.quiet();
    // Before row 018-86: two decodes here, the first file's and then the other seven's.
    expect(rekeys()).toEqual([expect.stringContaining(`re-keyed ${COUNT} of ${COUNT} files`)]);
  });
});
