/**
 * Row 005-170 (spec 005 D6): every installed copy of `references/catalog.md` is the catalog
 * rendered from this tree's `reference/*.json`, and every live skill points at it. Offline and
 * fail closed: a missing or malformed input file, or a missing copy, fails here; nothing skips.
 * The fix is `pnpm exec tsx scripts/reference.ts` (`reference/README.md`).
 */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { REFERENCE_FILES } from "../../scripts/reference-format.js";
import { CATALOG_COPIES, generate, SKILL_COPIES } from "../../scripts/reference-generate.js";

const ROOT = join(import.meta.dirname, "../..");
const scratch = mkdtempSync(join(tmpdir(), "squeal-reference-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const command = { name: "status", description: "Prints.", example: "squeal status", flags: [] };
const setting = { name: "a.b", description: "A setting.", default: "1" };

/** A tree holding the four input files, `override` replacing any of them. */
function tree(override: Partial<Record<keyof typeof REFERENCE_FILES, string | null>> = {}) {
  const root = mkdtempSync(join(scratch, "tree-"));
  mkdirSync(join(root, "reference"));
  const inputs = {
    commands: JSON.stringify([command]),
    repository: JSON.stringify([setting]),
    host: JSON.stringify([setting]),
    pools: JSON.stringify([setting]),
    ...override,
  };
  for (const [kind, text] of Object.entries(inputs)) {
    if (text !== null) writeFileSync(join(root, REFERENCE_FILES[kind as "host"]), text);
  }
  return root;
}

describe("this tree's catalog", () => {
  it("is in every live skill, byte for byte the render of reference/*.json", () => {
    const result = generate(ROOT, { check: true });
    expect(result.problems).toEqual([]);
    expect(result.stale).toEqual([]);
  });

  it("is pointed at from every live skill", () => {
    for (const skill of SKILL_COPIES) {
      expect(readFileSync(join(ROOT, skill), "utf8"), skill).toContain("`references/catalog.md`");
    }
  });
});

describe("generation", () => {
  it("writes the four copies, then finds none stale", () => {
    const root = tree();
    expect(generate(root, { check: true }).stale).toEqual(CATALOG_COPIES);
    expect(generate(root, { check: false })).toEqual({ problems: [], stale: CATALOG_COPIES });
    expect(generate(root, { check: true })).toEqual({ problems: [], stale: [] });
    const texts = CATALOG_COPIES.map((copy) => readFileSync(join(root, copy), "utf8"));
    expect(new Set(texts).size).toBe(1);
    expect(texts[0]).toMatch(/^# Squeal reference\n/);
  });

  it("names a copy that drifted, and leaves it alone in a check", () => {
    const root = tree();
    generate(root, { check: false });
    const copy = CATALOG_COPIES[2] as string;
    writeFileSync(join(root, copy), "edited by hand\n");
    expect(generate(root, { check: true }).stale).toEqual([copy]);
    expect(readFileSync(join(root, copy), "utf8")).toBe("edited by hand\n");
  });

  it("fails closed on a missing, empty or malformed input, writing nothing", () => {
    const missing = tree({ pools: null });
    expect(generate(missing, { check: false })).toEqual({
      problems: ["reference/pools.json: missing"],
      stale: [],
    });
    const empty = tree({ host: "[]", commands: "{" });
    const { problems } = generate(empty, { check: false });
    expect(problems).toHaveLength(2);
    expect(problems[0]).toMatch(/^reference\/commands\.json: not JSON/);
    expect(problems[1]).toBe("reference/host.json: holds no entries");
    for (const root of [missing, empty]) {
      expect(() => readFileSync(join(root, CATALOG_COPIES[0] as string))).toThrow(/ENOENT/);
    }
  });

  it("writes beside each skill's own files", () => {
    for (const [i, copy] of CATALOG_COPIES.entries()) {
      expect(dirname(dirname(copy))).toBe(dirname(SKILL_COPIES[i] as string));
    }
  });
});
