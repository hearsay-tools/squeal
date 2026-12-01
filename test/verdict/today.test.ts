import { describe, expect, it } from "vitest";
import { CASES } from "./cases.js";
import { today } from "./today.js";

/*
 * Row 011-475: verdict table run only through `today()`. Row 011-476 adds a
 * second adapter over `src/core/verdict/` and runs the same `CASES`.
 */

describe("verdict table through today's functions (row 011-475)", () => {
  it.each(CASES)("$id: $name", (c) => {
    expect(today(c)).toEqual(c.expected);
  });
});
