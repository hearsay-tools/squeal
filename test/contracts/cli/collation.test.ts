import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  COLLATION_LOCALES,
  collationCorpus,
  collationFile,
  collationLines,
  collationText,
} from "./collation.js";

/*
 * Spec 032 D10: the collation corpus is the order this Node's ICU gives now.
 * A Node upgrade whose ICU moves the order fails here until the files are
 * rewritten (`pnpm exec tsx test/contracts/cli/collation.ts --write`), and the
 * rewrite then fails the Rust job until `squeal-code`'s collator follows.
 */

describe("collation corpus (spec 032 D10)", () => {
  it("holds at least 1,000 distinct path-like strings", () => {
    const corpus = collationCorpus();
    expect(new Set(corpus).size).toBe(corpus.length);
    expect(corpus.length).toBeGreaterThanOrEqual(1000);
    expect(corpus.some((s) => [...s].some((c) => (c.codePointAt(0) ?? 0) > 0x7f))).toBe(true);
  });

  it.each(COLLATION_LOCALES)("collation-%s.txt is the order Node's ICU gives", (locale) => {
    expect(readFileSync(collationFile(locale), "utf8")).toBe(collationText(collationLines(locale)));
  });
});
