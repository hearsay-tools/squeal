import { describe, expect, it } from "vitest";
import { again, RETRY } from "../../../src/core/scheduler/placement/retry.js";

/*
 * Row 026-85 (spec 026, research/run-placement.md slice 4): the three
 * "run it there again" limits live in one table beside placement and are
 * checked through `again(cause, done)`.
 */

describe("retry (row 026-85)", () => {
  it("defines the three retry limits", () => {
    expect(RETRY).toStrictEqual({ differs: 2, late: 3, dropped: 1 });
  });

  it("checks each cause at its boundary", () => {
    expect(again("differs", 0)).toBe(true);
    expect(again("differs", 1)).toBe(true);
    expect(again("differs", 2)).toBe(false);
    expect(again("differs", 3)).toBe(false);

    expect(again("late", 0)).toBe(true);
    expect(again("late", 1)).toBe(true);
    expect(again("late", 2)).toBe(true);
    expect(again("late", 3)).toBe(false);
    expect(again("late", 4)).toBe(false);

    expect(again("dropped", 0)).toBe(true);
    expect(again("dropped", 1)).toBe(false);
    expect(again("dropped", 2)).toBe(false);
  });
});
