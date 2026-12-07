import { describe, expect, it } from "vitest";
import { buildDeclaredIndex } from "../../src/core/reach/declared.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): each `inputs` rule is
 * compiled once against the present paths, never per (source, test file)
 * pair, and `--without-input` drops every rule whose input glob it names.
 */

const PRESENT = ["fixtures/a.json", "fixtures/b.json", "docs/x.md", "src/one.ts"];
const SUITE = ["test/a.test.ts", "test/e2e/b.test.ts", "test/c.test.ts"];

describe("buildDeclaredIndex", () => {
  it("gives a list rule's paths to every test file", () => {
    const index = buildDeclaredIndex(["fixtures/**"], PRESENT, SUITE);
    expect(index.rules).toHaveLength(1);
    expect([...(index.rules[0]?.paths ?? [])].sort()).toEqual([
      "fixtures/a.json",
      "fixtures/b.json",
    ]);
    expect([...(index.rules[0]?.testIndexes ?? [])]).toEqual([0, 1, 2]);
    expect(index.patternsFor(2, "fixtures/a.json").map((r) => r.input)).toEqual(["fixtures/**"]);
    expect(index.patternsFor(2, "src/one.ts")).toEqual([]);
    expect([...index.pathsFor(1)].sort()).toEqual(["fixtures/a.json", "fixtures/b.json"]);
  });

  it("gives a map entry's paths only to the test files its glob matches, one rule per input glob", () => {
    const index = buildDeclaredIndex(
      { "test/e2e/**": ["fixtures/a.json", "docs/**"], "test/*.test.ts": ["fixtures/**"] },
      PRESENT,
      SUITE,
    );
    expect(index.rules.map((r) => [r.tests, r.input])).toEqual([
      ["test/e2e/**", "fixtures/a.json"],
      ["test/e2e/**", "docs/**"],
      ["test/*.test.ts", "fixtures/**"],
    ]);
    expect(index.patternsFor(1, "fixtures/a.json").map((r) => r.input)).toEqual([
      "fixtures/a.json",
    ]);
    expect(index.patternsFor(0, "fixtures/a.json").map((r) => r.input)).toEqual(["fixtures/**"]);
    expect(index.patternsFor(0, "docs/x.md")).toEqual([]);
    expect([...index.pathsFor(1)].sort()).toEqual(["docs/x.md", "fixtures/a.json"]);
  });

  it("drops every rule whose input glob --without-input names, in either shape", () => {
    const index = buildDeclaredIndex(
      { "test/e2e/**": ["fixtures/**"], "test/*.test.ts": ["fixtures/**", "docs/**"] },
      PRESENT,
      SUITE,
    );
    const without = index.withoutPatterns(["fixtures/**"]);
    expect(without.rules.map((r) => r.input)).toEqual(["docs/**"]);
    expect(without.patternsFor(0, "fixtures/a.json")).toEqual([]);
    expect(without.patternsFor(0, "docs/x.md").map((r) => r.input)).toEqual(["docs/**"]);
    // The original index is untouched.
    expect(index.patternsFor(0, "fixtures/a.json")).toHaveLength(1);
    expect(index.withoutPatterns([])).toBe(index);
  });

  it("matches each glob once over the present paths, not per pair", () => {
    let calls = 0;
    const present = new Proxy(PRESENT, {
      get(target, key, receiver) {
        if (key === Symbol.iterator) calls++;
        return Reflect.get(target, key, receiver);
      },
    });
    const index = buildDeclaredIndex({ "test/**": ["fixtures/**", "docs/**"] }, present, SUITE);
    for (let t = 0; t < SUITE.length; t++) for (const p of PRESENT) index.patternsFor(t, p);
    expect(calls).toBe(1);
  });
});
