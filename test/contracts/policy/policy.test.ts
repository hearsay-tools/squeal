import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CASES_FILE, casesText, generatePolicyCases } from "./generate.js";

/*
 * Row 032-11: `cases.jsonl` is what TypeScript's policy loader gives now. A
 * change that moves any output fails here until the file is rewritten
 * (`pnpm exec tsx test/contracts/policy/generate.ts --write`), and the rewrite
 * then fails `squeal-policy`'s contract test until Rust follows.
 */

/** Each kind of case, by the TypeScript function it pins. */
const KINDS = ["defaults", "load", "ignoredConfig", "vitestExcluded"];

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind: string; name: string };
  return `${kind} "${name}"`;
};

describe("golden policy cases (spec 032, row 032-11)", () => {
  it("cases.jsonl is what the TypeScript policy loader gives now", () => {
    const generated = generatePolicyCases();
    const stored = readFileSync(CASES_FILE, "utf8");
    if (stored !== casesText(generated)) {
      const lines = stored.split("\n");
      const differing = generated
        .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
        .filter((d) => d !== null);
      expect.fail(
        `cases.jsonl differs from the TypeScript policy loader (${lines.length - 1} stored lines, ` +
          `${generated.length} generated); differing: ${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/policy/generate.ts --write` only for a " +
          "deliberate change, and make squeal-policy follow.",
      );
    }
  }, 60_000);

  it("holds every kind, and no other", () => {
    const kinds = new Set(
      readFileSync(CASES_FILE, "utf8")
        .trimEnd()
        .split("\n")
        .map((line) => (JSON.parse(line) as { kind: string }).kind),
    );
    expect([...kinds].sort()).toEqual([...KINDS].sort());
  });
});
