import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { catchUpRepo } from "./catch-up-fixture.js";
import { B, dormantSide, FILES, keyOf } from "./dormant-fixture.js";
import { DATA, edited, listed, policyOf, readerOf } from "./dormant-runtime-fixture.js";

/*
 * Row 026-106 (spec 026 D28.3; review `0.1.755-r2.md`, "Deletion wake"): a
 * dormant worktree adopted B's stored pass at its tentative key, and the
 * store holds `DATA` as B's observed entry (CI's, or an earlier run's).
 * Deleting `DATA` unkeys B and, `DATA` now a closure path through that
 * entry, asks a wake; the woken baseline's verified walk keyed B again at
 * the stored key with the file still missing, so B read current from a pass
 * that read the file. A verified walk's key now names a missing runtime
 * file: no pass from a run with the file is adopted, and the awake worktree
 * runs B. The file back keys B at the stored key, which adopts again. The
 * wake rule is today's: the deletion still wakes.
 */

describe("a woken walk with a required runtime file missing (row 026-106)", {
  timeout: 60_000,
}, () => {
  it("adopts no stored pass: B is keyed apart, runs at the new key, and adopts again when the file returns", async () => {
    const { side, remote, stored, runner } = await listed({ observedAtStart: true });
    expect(side.current(B), "B adopted while dormant").toBe(true);
    expect(keyOf(side, B)).toBe(stored);
    const text = readFileSync(join(side.root, DATA), "utf8");

    rmSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(remote.wakes(), "the deletion asks a wake, as before the row").toBe(1);
    await expect.poll(() => readerOf(side)?.verified, { timeout: 20_000 }).toBe(true);
    await side.rest();
    const missing = keyOf(side, B);
    expect(missing, "keyed, so the awake worktree runs it").not.toBeNull();
    expect(missing, "not the key of the pass that read the file").not.toBe(stored);
    expect(readerOf(side)).toMatchObject({
      key: missing,
      paths: [DATA],
      conflicts: [],
      verified: true,
      missing: [DATA],
    });
    // A miss at the new key: the awake worktree runs B, not current until that run ends.
    await expect.poll(() => runner.runsOf(B).length, { timeout: 20_000 }).toBeGreaterThan(0);
    await side.rest();

    const runs = runner.runsOf(B).length;
    writeFileSync(join(side.root, DATA), text);
    await edited(side, DATA);
    expect(keyOf(side, B), "the file back: the stored key").toBe(stored);
    expect(side.current(B), "adopted again").toBe(true);
    expect(runner.runsOf(B).length, "with no run").toBe(runs);
    expect(readerOf(side)).toMatchObject({ key: stored, paths: [DATA], conflicts: [] });
    expect(readerOf(side)?.missing).toBeUndefined();
  });
});

describe("an awake worktree whose runtime file goes missing (row 026-106)", {
  timeout: 60_000,
}, () => {
  it("keys the reader apart and runs it; the file back adopts the pass that read it", async () => {
    const repo = catchUpRepo(FILES, [DATA]);
    const { side, runner } = await dormantSide({
      dormant: false,
      repo,
      files: FILES,
      policy: policyOf(),
    });
    await side.scheduler.requestFullSuite();
    await expect.poll(() => side.current(B), { timeout: 20_000 }).toBe(true);
    await side.rest();
    const present = keyOf(side, B);
    const runs = runner.runsOf(B).length;
    const text = readFileSync(join(side.root, DATA), "utf8");
    rmSync(join(side.root, DATA));
    await edited(side, DATA);
    expect(keyOf(side, B)).not.toBe(present);
    await expect.poll(() => runner.runsOf(B).length, { timeout: 20_000 }).toBe(runs + 1);
    await side.rest();
    writeFileSync(join(side.root, DATA), text);
    await edited(side, DATA);
    expect(keyOf(side, B)).toBe(present);
    expect(side.current(B)).toBe(true);
    expect(runner.runsOf(B).length).toBe(runs + 1);
  });
});
