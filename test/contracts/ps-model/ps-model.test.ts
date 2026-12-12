import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { generatePsModel, PS_MODEL_FILE, psModelText } from "./generate.js";

/*
 * Row 032-20: `ps-model.jsonl` is what TypeScript's `ps` model stages give
 * now. A change that moves any output fails here until the file is
 * rewritten (`pnpm exec tsx test/contracts/ps-model/generate.ts --write`),
 * and the rewrite then fails `cargo test` until `squeal-ps` follows. Root
 * reads a mode-000 file, so the drift test is skipped there.
 */

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe.skipIf(process.getuid?.() === 0)(
  "golden ps model cases (spec 032 Wave 3b, row 032-20)",
  () => {
    it("ps-model.jsonl is what the TypeScript stages give now", async () => {
      const generated = await generatePsModel();
      const stored = readFileSync(PS_MODEL_FILE, "utf8");
      if (stored !== psModelText(generated)) {
        const lines = stored.split("\n");
        const differing = generated
          .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
          .filter((d) => d !== null);
        expect.fail(
          `ps-model.jsonl differs from the TypeScript stages (${lines.length - 1} stored lines, ` +
            `${generated.length} generated); differing: ` +
            `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
            "Rewrite it with `pnpm exec tsx test/contracts/ps-model/generate.ts --write` only for " +
            "a deliberate change, and add a rust-parity row.",
        );
      }
    }, 120_000);

    it("covers every kind the Rust test reads", () => {
      const kinds = new Set(
        readFileSync(PS_MODEL_FILE, "utf8")
          .trimEnd()
          .split("\n")
          .slice(1)
          .map((line) => (JSON.parse(line) as { kind: string }).kind),
      );
      expect([...kinds].sort()).toEqual([
        "antigravityInstalled",
        "checkouts",
        "containerBlock",
        "containers",
        "host",
        "hostOf",
        "measure",
        "parseMark",
        "settings",
        "storeProcessLines",
        "storeProcessOf",
      ]);
    });
  },
);
