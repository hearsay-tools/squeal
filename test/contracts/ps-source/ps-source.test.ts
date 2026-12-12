import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { generatePsSource, PS_SOURCE_FILE, psSourceText } from "./generate.js";

/*
 * Row 032-18: `ps-source.jsonl` is what TypeScript's `PsSource`
 * implementations give now. A change that moves any output fails here until
 * the file is rewritten (`pnpm exec tsx test/contracts/ps-source/generate.ts
 * --write`), and the rewrite then fails `cargo test` until `squeal-ps`
 * follows. Root reads a mode-000 file, so the unreadable cases differ there.
 */

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe.skipIf(process.getuid?.() === 0)(
  "golden ps source cases (spec 032 Wave 3, row 032-18)",
  () => {
    it("ps-source.jsonl is what the TypeScript sources give now", () => {
      const generated = generatePsSource();
      const stored = readFileSync(PS_SOURCE_FILE, "utf8");
      if (stored !== psSourceText(generated)) {
        const lines = stored.split("\n");
        const differing = generated
          .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
          .filter((d) => d !== null);
        expect.fail(
          `ps-source.jsonl differs from the TypeScript sources (${lines.length - 1} stored lines, ` +
            `${generated.length} generated); differing: ` +
            `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
            "Rewrite it with `pnpm exec tsx test/contracts/ps-source/generate.ts --write` only for " +
            "a deliberate change, and add a rust-parity row.",
        );
      }
    }, 60_000);

    it("covers both kinds the Rust test reads", () => {
      const kinds = new Set(
        readFileSync(PS_SOURCE_FILE, "utf8")
          .trimEnd()
          .split("\n")
          .slice(1)
          .map((line) => (JSON.parse(line) as { kind: string }).kind),
      );
      expect([...kinds].sort()).toEqual(["darwin", "proc"]);
    });
  },
);
