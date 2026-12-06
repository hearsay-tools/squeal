import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { B, calls, keyOf } from "./dormant-fixture.js";
import { DATA, listed, policyOf, readerOf, rule } from "./dormant-runtime-fixture.js";

/*
 * Row 026-111 (spec 026 D28.3 as amended 2026-12-06): a runtime file the
 * test run itself creates (`createdByRun`), missing in a fresh worktree,
 * keys B tentatively as present, so the dormant lookup adopts the result a
 * worktree with the file stored. Anything but a missing file still
 * conflicts. The fixture is `dormant-runtime-fixture.ts`.
 */

const created = policyOf([{ ...rule(), createdByRun: true }]);

describe("a dormant lookup over a createdByRun runtime file (row 026-111)", {
  timeout: 60_000,
}, () => {
  it("adopts the stored result for a reader whose createdByRun file is missing", async () => {
    const { side, remote, stored, counts, runner } = await listed({
      before: created,
      after: created,
      missing: true,
    });
    expect(runner.runs, "nothing ran").toEqual([]);
    expect(side.current(B), "B adopted").toBe(true);
    expect(keyOf(side, B), "the key the worktree with the file stored under").toBe(stored);
    expect(readerOf(side)).toEqual({
      testFile: { project: "", path: B },
      key: stored,
      paths: [DATA],
      conflicts: [],
      verified: false,
      createdByRun: [DATA],
    });
    expect(remote.wakes()).toBe(0);
    expect(calls(counts)).toEqual({});
  });

  it("adopts nothing when a directory stands where the createdByRun file goes", async () => {
    const { side } = await listed({
      before: created,
      after: created,
      missing: true,
      meanwhile: async (dormant) => mkdirSync(join(dormant.root, DATA)),
    });
    expect(side.current(B)).toBe(false);
    expect(keyOf(side, B)).toBeNull();
    expect(readerOf(side)?.conflicts).toEqual([{ path: DATA, reason: "directory" }]);
  });

  it("adopts nothing for an undeclared runtime file missing at the listing (control)", async () => {
    const { side } = await listed({ missing: true });
    expect(side.current(B)).toBe(false);
    expect(readerOf(side)?.conflicts).toEqual([{ path: DATA, reason: "missing" }]);
  });
});
