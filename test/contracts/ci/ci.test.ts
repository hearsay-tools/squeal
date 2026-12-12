import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CI_FILE, ciText, generateCi } from "./generate.js";

/*
 * Spec 032 D13 (rows 018-108, 018-109, 018-110): `ci.jsonl` is what
 * TypeScript's `ci` code gives now. A change that moves any output fails
 * here until the file is rewritten (`pnpm exec tsx
 * test/contracts/ci/generate.ts --write`) and a rust-parity row says so.
 * Linux only: the `git-names` cases need names no UTF-8 reads, which macOS
 * and Windows refuse.
 */

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe.skipIf(process.platform !== "linux")("golden ci cases (spec 032 D13)", () => {
  it("ci.jsonl is what the TypeScript ci code gives now", async () => {
    const generated = await generateCi();
    const stored = readFileSync(CI_FILE, "utf8");
    if (stored !== ciText(generated)) {
      const lines = stored.split("\n");
      const differing = generated
        .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
        .filter((d) => d !== null);
      expect.fail(
        `ci.jsonl differs from the TypeScript ci code (${lines.length - 1} stored lines, ` +
          `${generated.length} generated); differing: ` +
          `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/ci/generate.ts --write` only for " +
          "a deliberate change, and add a rust-parity row.",
      );
    }
  }, 120_000);

  it("covers every kind the README lists", () => {
    const kinds = new Set(
      readFileSync(CI_FILE, "utf8")
        .trimEnd()
        .split("\n")
        .slice(1)
        .map((line) => (JSON.parse(line) as { kind: string }).kind),
    );
    expect([...kinds].sort()).toEqual([
      "end-child-start",
      "git-names",
      "withheld-export",
      "withheld-record",
    ]);
  });
});
