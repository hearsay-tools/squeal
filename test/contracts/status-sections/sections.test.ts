import { describe, expect, it } from "vitest";
import { GROUPS, groupText, storedText } from "./generate.js";

/*
 * Row 032-14: each golden file of `test/contracts/status-sections/` is
 * what the TypeScript section functions give now. A change that moves any
 * output fails here until the file is rewritten
 * (`pnpm exec tsx test/contracts/status-sections/generate.ts --write`), and
 * the rewrite then fails `cargo test -p squeal-sections` until the port follows.
 */

const caseOf = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe("status sections golden files (row 032-14)", () => {
  for (const group of GROUPS) {
    it(`${group.group}.jsonl is what the TypeScript functions give now`, async () => {
      const generated = await groupText(group);
      const stored = storedText(group);
      if (generated === stored) return;
      const ours = generated.split("\n");
      const theirs = stored.split("\n");
      const differing = ours
        .map((line, i) => (line === theirs[i] ? null : caseOf(line)))
        .filter((d) => d !== null);
      expect.fail(
        `${group.group}.jsonl differs from the TypeScript functions ` +
          `(${theirs.length - 1} stored lines, ${ours.length - 1} generated); differing: ` +
          `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/status-sections/generate.ts --write` " +
          "for a deliberate change, then follow it in `rust/crates/squeal-sections`.",
      );
    }, 120_000);
  }
});
