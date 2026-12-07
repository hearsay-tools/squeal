import { describe, expect, it } from "vitest";
import { CATCHUP_QUIET_MS } from "../../src/core/scheduler/quiet.js";
import {
  A,
  allCurrent,
  catchUpEnd,
  catchUpRuns,
  DEMOTED,
  FILES,
  OWN,
} from "./catch-up-quiet-fixture.js";
import { started } from "./edit-cut-fixture.js";
import { settle } from "./tier-yields-fixture.js";

/*
 * Row 011-495 (spec 011 C4 step 5 as amended 2026-12-07), through the
 * scheduler on a virtual clock (row 011-368): a pure leaf edit, which
 * queues only its own test file, leaves the lane's catch-up its first end;
 * an edit of a file already queued as catch-up starts the wait again at the
 * content re-key, though the settle makes the file recent (`wasCatchUp`).
 * The units are `catch-up-quiet-leaf.test.ts`.
 */

describe("catch-up's wait and a leaf edit (row 011-495)", { timeout: 120_000 }, () => {
  it("a leaf edit 60 s on leaves the wait its end: catch-up runs 120 s after the first edit", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    const before = side.runner.runs.length;
    await side.edit("watch", A);
    await settle(side);
    const end = catchUpEnd(side);
    expect(end).toBe(side.now() + CATCHUP_QUIET_MS);

    side.advance(60_000);
    await side.edit("watch", OWN.path);
    await settle(side);
    expect(side.current(OWN.path)).toBe(true);
    // Red before row 011-495: the leaf edit started the wait again, to 180 s.
    expect(catchUpEnd(side)).toBe(end);
    expect(catchUpRuns(side, before)).toEqual([]);

    side.advance((end ?? 0) - side.now() - 1);
    await settle(side);
    expect(catchUpRuns(side, before)).toEqual([]);
    side.advance(1);
    await settle(side);
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
  });

  it("an edit of a file queued as catch-up starts the wait again, though it then runs as an edit's", async () => {
    const { side } = await started(FILES, { clock: "virtual" });
    const before = side.runner.runs.length;
    await side.edit("watch", A);
    await settle(side);
    const slow = DEMOTED[0]?.path ?? "";
    expect(side.current(slow)).toBe(false);

    side.advance(60_000);
    const at = side.now();
    await side.edit("watch", slow);
    await settle(side);
    // The edit's tier ran the file; the rest of the catch-up waits from the edit.
    expect(side.current(slow)).toBe(true);
    expect(catchUpEnd(side)).toBe(at + CATCHUP_QUIET_MS);
    expect(catchUpRuns(side, before)).toEqual([]);

    side.advance(CATCHUP_QUIET_MS);
    await settle(side);
    expect(catchUpRuns(side, before).length).toBeGreaterThan(0);
    expect(allCurrent(side)).toBe(true);
  });
});
