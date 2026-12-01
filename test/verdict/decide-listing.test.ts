import { describe, expect, it } from "vitest";
import { countsOf, verdictOf } from "../../src/core/verdict/decide.js";
import { reading } from "./decide-fixture.js";

/*
 * Row 011-476 (split under 011-477, review 0.1.711 N1): pure table for the
 * unlisted listing/install rule in `src/core/verdict/decide.ts`.
 */

describe("unlisted combinations (row 011-476)", () => {
  const cases: [boolean, boolean, boolean, boolean | undefined, boolean, boolean][] = [];
  for (const listingPending of [false, true]) {
    for (const fixed of [false, true]) {
      for (const whole of [false, true]) {
        for (const closuresMayChange of [undefined, false, true] as const) {
          for (const awaitingInstall of [false, true]) {
            const expected =
              (listingPending && (!fixed || whole || closuresMayChange === true)) ||
              awaitingInstall;
            cases.push([
              listingPending,
              fixed,
              whole,
              closuresMayChange,
              awaitingInstall,
              expected,
            ]);
          }
        }
      }
    }
  }

  it.each(cases)(
    "listingPending=%s fixed=%s whole=%s closuresMayChange=%s awaitingInstall=%s -> %s",
    (listingPending, fixed, whole, closuresMayChange, awaitingInstall, expected) => {
      const r = reading({
        listingPending,
        fixed,
        whole,
        ...(closuresMayChange === undefined ? {} : { closuresMayChange }),
        awaitingInstall,
      });
      expect(countsOf(r).unlisted).toBe(expected);
      expect(verdictOf(r).counts.unlisted).toBe(expected);
    },
  );
});
