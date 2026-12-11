import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { generatePresence, PRESENCE_FILE, presenceText } from "./generate.js";

/*
 * Row 032-12: `presence.jsonl` is what TypeScript's presence and identity
 * readers give now. A change that moves any output fails here until the
 * file is rewritten (`pnpm exec tsx test/contracts/presence/generate.ts
 * --write`), and the rewrite then fails `cargo test` until
 * `squeal-presence` follows.
 */

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe("golden presence cases (spec 032 Wave 2b, row 032-12)", () => {
  it("presence.jsonl is what the TypeScript presence readers give now", async () => {
    const generated = await generatePresence();
    const stored = readFileSync(PRESENCE_FILE, "utf8");
    if (stored !== presenceText(generated)) {
      const lines = stored.split("\n");
      const differing = generated
        .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
        .filter((d) => d !== null);
      expect.fail(
        `presence.jsonl differs from the TypeScript readers (${lines.length - 1} stored lines, ` +
          `${generated.length} generated); differing: ` +
          `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/presence/generate.ts --write` only for " +
          "a deliberate change, and add a rust-parity row.",
      );
    }
  }, 60_000);

  it("covers every kind the Rust test reads", () => {
    const kinds = new Set(
      readFileSync(PRESENCE_FILE, "utf8")
        .trimEnd()
        .split("\n")
        .slice(1)
        .map((line) => (JSON.parse(line) as { kind: string }).kind),
    );
    expect([...kinds].sort()).toEqual(["daemon", "gitHead", "identity"]);
  });
});
