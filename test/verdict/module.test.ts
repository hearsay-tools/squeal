import { describe, expect, it } from "vitest";
import { CASES } from "./cases.js";
import { throughModule } from "./module.js";

/*
 * Row 011-476: runs every case of `CASES` through `src/core/verdict/` directly
 * with the same expected values pinned by `today.test.ts`.
 */

describe("verdict table through src/core/verdict/ directly (row 011-476)", () => {
  it.each(CASES)("$id: $name", (c) => {
    expect(throughModule(c)).toEqual(c.expected);
  });
});
