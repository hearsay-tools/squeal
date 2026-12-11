import { describe, expect, it } from "vitest";
import { importedPasses } from "./daemon-kit.js";
import { dormantOf, freshClone, importOf } from "./dormant-import-kit.js";

/*
 * Row 018-80: the cost of keying a dormant worktree's files with an
 * import's observed entries, for a fresh store of 2,000 files of two
 * results each (Squawk's export holds 2,259 files, 39,553 results). It runs in the
 * daemon's background at the reader's callback, never on a hook path, and
 * writes what a start's lookup writes for the same files, in its slices of
 * 200 files: per check its id, its known state and its result's use, per
 * file its key row, and the refined revision moved and put back once. The
 * statements are counted, not timed, so the count fails on any machine.
 * Measured on 2026-12-05 (16 vCPUs, load 1 to 2): `requestImports` took
 * 382 to 501 ms, with 14,002 statements.
 */

const FILES = 2_000;
/** The exported results: two of each file. */
const CHECKS = 2 * FILES;

describe("the cost of an import's keying in a dormant worktree (row 018-80)", {
  timeout: 120_000,
}, () => {
  it(`keys ${FILES} files in slices, three statements a check and one a file, with no run`, async () => {
    const { dev } = await freshClone(FILES);
    const a = await dormantOf(dev, FILES);
    await a.imported();
    expect(importedPasses(a.d)).toBe(FILES);
    expect(importOf(dev)).toMatchObject({ testFiles: FILES, currentFiles: FILES });
    expect(a.d.runner.runs).toEqual([]);
    expect(a.logs).toContain(
      `CI results: keyed ${FILES} files with the import's observed entries, ${FILES} current`,
    );
    expect(a.taken).toHaveLength(1);
    const counts: Record<string, number> = {};
    for (const s of a.taken[0]?.statements ?? []) counts[s] = (counts[s] ?? 0) + 1;
    expect(counts).toEqual({
      "INSERT INTO checks": CHECKS,
      "UPDATE results SET": CHECKS,
      // Row 025-62: a check's state is an upsert; the files' rows and the two markers stay REPLACE.
      "INSERT INTO known_states": CHECKS,
      "INSERT OR REPLACE": FILES + 2,
    });
  });
});
