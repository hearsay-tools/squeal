import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { generatePsSnapshot, PS_SNAPSHOT_FILE, psSnapshotText } from "./generate.js";

/*
 * Row 032-23: `ps-snapshot.jsonl` is what TypeScript's `psCommand` prints
 * and exits with now. A change that moves any output fails here until the
 * file is rewritten (`pnpm exec tsx test/contracts/ps-snapshot/generate.ts
 * --write`), and the rewrite then fails the Rust replay until `squeal ps`
 * follows. Root reads a mode-000 folder, so the drift test is skipped there.
 */

const nameOf = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { name } = JSON.parse(line) as { name?: string };
  return name === undefined ? "the header" : `"${name}"`;
};

describe.skipIf(process.getuid?.() === 0)(
  "golden squeal ps command cases (spec 032 Wave 3c, row 032-23)",
  () => {
    it("ps-snapshot.jsonl is what psCommand gives now", async () => {
      const generated = await generatePsSnapshot();
      const stored = readFileSync(PS_SNAPSHOT_FILE, "utf8");
      if (stored !== psSnapshotText(generated)) {
        const lines = stored.split("\n");
        const differing = generated
          .map((line, i) => (line === lines[i] ? null : nameOf(line)))
          .filter((d) => d !== null);
        expect.fail(
          `ps-snapshot.jsonl differs from psCommand (${lines.length - 1} stored lines, ` +
            `${generated.length} generated); differing: ` +
            `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
            "Rewrite it with `pnpm exec tsx test/contracts/ps-snapshot/generate.ts --write` only for " +
            "a deliberate change, and add a rust-parity row.",
        );
      }
    }, 300_000);

    it("names every case once, and every line has the contract's keys", () => {
      const lines = readFileSync(PS_SNAPSHOT_FILE, "utf8").trimEnd().split("\n");
      expect(JSON.parse(lines[0] ?? "")).toEqual({ contract: "squeal-ps-snapshot" });
      const cases = lines
        .slice(1)
        .map((l) => JSON.parse(l) as Record<string, Record<string, unknown>>);
      const names = cases.map((c) => c.name);
      expect(new Set(names).size).toBe(names.length);
      for (const c of cases) {
        expect(Object.keys(c)).toEqual(["name", "input", "output"]);
        expect(Object.keys(c.output ?? {})).toEqual([
          "code",
          "stdout",
          "stderr",
          "waits",
          "docker",
          "signalled",
        ]);
      }
    });
  },
);
